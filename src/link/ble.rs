//! Bluetooth LE (GATT) link, for models without a serial channel.

use std::sync::{Arc, Mutex};

use windows::core::Result as WinResult;
use windows::Devices::Bluetooth::GenericAttributeProfile::{
    GattCharacteristic, GattCharacteristicProperties, GattCharacteristicsResult,
    GattClientCharacteristicConfigurationDescriptorValue, GattCommunicationStatus,
    GattDeviceService, GattDeviceServicesResult, GattValueChangedEventArgs, GattWriteOption,
};
use windows::Devices::Bluetooth::{
    BluetoothCacheMode, BluetoothConnectionStatus, BluetoothLEDevice,
};
use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
use windows::Storage::Streams::{DataReader, DataWriter};

use super::{ble_ids, OnData, Pipe};
use crate::model::Proto;

pub struct Ble {
    device: BluetoothLEDevice,
    service: GattDeviceService,
    write: GattCharacteristic,
    notify: GattCharacteristic,
    with_response: bool,
    value_token: EventRegistrationToken,
    status_token: EventRegistrationToken,
    open: bool,
}

fn text(e: windows::core::Error) -> String {
    format!("Bluetooth LE connection failed ({:#010x})", e.code().0)
}

pub fn open(addr: u64, proto: Proto, on_data: OnData) -> Result<Ble, String> {
    let device = BluetoothLEDevice::FromBluetoothAddressAsync(addr)
        .and_then(|o| o.get())
        .map_err(|_| "The device could not be found nearby".to_string())?;
    let found = find(&device, proto).map_err(text)?;
    let Some((service, write, notify)) = found else {
        let _ = device.Close();
        return Err("The device did not open its control service".into());
    };
    subscribe(device, service, write, notify, on_data).map_err(text)
}

type Parts = (GattDeviceService, GattCharacteristic, GattCharacteristic);

fn find(device: &BluetoothLEDevice, proto: Proto) -> WinResult<Option<Parts>> {
    let (want_service, want_write, want_notify) = ble_ids(proto);
    let services: GattDeviceServicesResult =
        device.GetGattServicesWithCacheModeAsync(BluetoothCacheMode::Uncached)?.get()?;
    if services.Status()? != GattCommunicationStatus::Success {
        return Ok(None);
    }
    for service in services.Services()? {
        if service.Uuid()?.data1 != want_service {
            continue;
        }
        let chars: GattCharacteristicsResult =
            service.GetCharacteristicsWithCacheModeAsync(BluetoothCacheMode::Uncached)?.get()?;
        let (mut write, mut notify) = (None, None);
        for c in chars.Characteristics()? {
            let id = c.Uuid()?.data1;
            if id == want_write {
                write = Some(c);
            } else if id == want_notify {
                notify = Some(c);
            }
        }
        if let (Some(w), Some(n)) = (write, notify) {
            return Ok(Some((service, w, n)));
        }
    }
    Ok(None)
}

fn subscribe(
    device: BluetoothLEDevice,
    service: GattDeviceService,
    write: GattCharacteristic,
    notify: GattCharacteristic,
    on_data: OnData,
) -> WinResult<Ble> {
    let sink = Arc::new(Mutex::new(on_data));
    let s = sink.clone();
    let value_token = notify.ValueChanged(&TypedEventHandler::new(
        move |_, args: &Option<GattValueChangedEventArgs>| {
            if let Some(a) = args {
                let buf = a.CharacteristicValue()?;
                let mut bytes = vec![0u8; buf.Length()? as usize];
                DataReader::FromBuffer(&buf)?.ReadBytes(&mut bytes)?;
                (s.lock().unwrap())(Some(&bytes));
            }
            Ok(())
        },
    ))?;
    let status_token = device.ConnectionStatusChanged(&TypedEventHandler::new(
        move |d: &Option<BluetoothLEDevice>, _| {
            if let Some(d) = d {
                if d.ConnectionStatus()? == BluetoothConnectionStatus::Disconnected {
                    (sink.lock().unwrap())(None);
                }
            }
            Ok(())
        },
    ))?;
    let props = notify.CharacteristicProperties()?;
    let mode = if props.contains(GattCharacteristicProperties::Notify) {
        GattClientCharacteristicConfigurationDescriptorValue::Notify
    } else {
        GattClientCharacteristicConfigurationDescriptorValue::Indicate
    };
    notify.WriteClientCharacteristicConfigurationDescriptorAsync(mode)?.get()?;
    let with_response = !write
        .CharacteristicProperties()?
        .contains(GattCharacteristicProperties::WriteWithoutResponse);
    Ok(Ble { device, service, write, notify, with_response, value_token, status_token, open: true })
}

impl Pipe for Ble {
    fn write(&mut self, data: &[u8]) -> Result<(), String> {
        let go = || -> WinResult<GattCommunicationStatus> {
            let w = DataWriter::new()?;
            w.WriteBytes(data)?;
            let option = if self.with_response {
                GattWriteOption::WriteWithResponse
            } else {
                GattWriteOption::WriteWithoutResponse
            };
            self.write.WriteValueWithOptionAsync(&w.DetachBuffer()?, option)?.get()
        };
        match go() {
            Ok(GattCommunicationStatus::Unreachable) => {
                Err("The device closed the connection".into())
            }
            Ok(_) => Ok(()),
            Err(e) => Err(text(e)),
        }
    }

    fn close(&mut self) {
        if std::mem::take(&mut self.open) {
            let _ = self.device.RemoveConnectionStatusChanged(self.status_token);
            let _ = self.notify.RemoveValueChanged(self.value_token);
            let _ = self.service.Close();
            let _ = self.device.Close();
        }
    }
}

impl Drop for Ble {
    fn drop(&mut self) {
        self.close();
    }
}
