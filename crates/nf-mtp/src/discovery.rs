//! Finding phones on the USB bus.
//!
//! Discovery only reads the USB registry (IOKit on macOS) through
//! [`nusb::list_devices`]: no device is opened and no MTP session is started,
//! so it is cheap enough to poll every couple of seconds from the UI.

use std::fmt;

use nf_i18n::{tf, tr};

/// USB class code for still-image devices (PTP, and MTP on many devices).
const CLASS_STILL_IMAGE: u8 = 0x06;
/// Vendor-specific USB class (Android's MTP interface uses it).
const CLASS_VENDOR: u8 = 0xFF;
/// Android Debug Bridge interface: vendor class, subclass 0x42, protocol 1.
const ADB_SUBCLASS: u8 = 0x42;
const ADB_PROTOCOL: u8 = 0x01;
/// Apple's vendor id. iPhones expose a PTP interface, but Finder already
/// handles them, so they are not offered as phones here.
const APPLE_VENDOR_ID: u16 = 0x05AC;

/// A stable identifier for a connected phone.
///
/// It is derived from the USB serial number when the device reports one
/// (Android phones do), so it stays the same across USB ports, replugs and USB
/// mode changes. Without a serial number it falls back to the USB port.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceId(String);

impl DeviceId {
    /// Wrap a string previously obtained from [`DeviceId::as_str`] (for
    /// example one persisted in a session file).
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The id for a device with this USB serial number.
    pub fn from_serial(serial: &str) -> Self {
        Self(format!("serial:{serial}"))
    }

    /// The id for a device without a serial number, identified by its port.
    pub(crate) fn from_port(vendor_id: u16, product_id: u16, bus: &str, ports: &[u8]) -> Self {
        let ports: Vec<String> = ports.iter().map(u8::to_string).collect();
        Self(format!(
            "port:{vendor_id:04x}:{product_id:04x}:{bus}-{}",
            ports.join(".")
        ))
    }

    /// The id as a string, suitable for persisting.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The USB serial number this id was made from, if any.
    pub(crate) fn serial(&self) -> Option<&str> {
        self.0.strip_prefix("serial:")
    }

    /// The `(vendor id, product id, "bus-ports")` this id was made from, if
    /// it is a port-based id.
    pub(crate) fn port(&self) -> Option<(u16, u16, &str)> {
        let rest = self.0.strip_prefix("port:")?;
        let mut parts = rest.splitn(3, ':');
        let vid = u16::from_str_radix(parts.next()?, 16).ok()?;
        let pid = u16::from_str_radix(parts.next()?, 16).ok()?;
        Some((vid, pid, parts.next()?))
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<String> for DeviceId {
    fn from(id: String) -> Self {
        Self(id)
    }
}

/// How a connected phone's USB connection is set up (the choice in the
/// phone's "Use USB for" notification).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UsbMode {
    /// "File transfer" (MTP): every file can be browsed and copied.
    FileTransfer,
    /// "Transfer photos" (PTP): only photo folders are visible. Opening still
    /// works; the UI may suggest switching to File transfer.
    PhotoTransfer,
    /// An Android phone that is connected but offers no file access, for
    /// example "Charging only" with USB debugging turned on. Opening it fails
    /// with [`PhoneError::NotInFileTransferMode`](crate::PhoneError::NotInFileTransferMode).
    NoFileTransfer,
}

impl UsbMode {
    /// Whether the phone's files can be browsed in this mode.
    pub fn can_browse(self) -> bool {
        !matches!(self, UsbMode::NoFileTransfer)
    }
}

/// A phone (or other MTP/PTP device) connected over USB.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhoneDevice {
    /// Stable id; pass it to [`open`](crate::open).
    pub id: DeviceId,
    /// Name for the sidebar, usually the model, e.g. "Pixel 8".
    pub name: String,
    /// Manufacturer, e.g. "Google" or "Samsung". Empty when unknown.
    pub vendor: String,
    /// USB vendor id.
    pub vendor_id: u16,
    /// USB product id (it changes with the USB mode on most phones).
    pub product_id: u16,
    /// How the phone's USB connection is set up.
    pub mode: UsbMode,
}

/// The part of a USB interface descriptor that classification looks at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InterfaceSummary {
    pub class: u8,
    pub subclass: u8,
    pub protocol: u8,
    /// The interface's name string ("MTP" or "PTP" on Android), if published.
    pub name: Option<String>,
}

/// The part of a USB device that classification and naming look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UsbSummary {
    pub vendor_id: u16,
    pub product_id: u16,
    pub class: u8,
    pub subclass: u8,
    pub protocol: u8,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub serial: Option<String>,
    pub bus: String,
    pub ports: Vec<u8>,
    pub interfaces: Vec<InterfaceSummary>,
}

impl UsbSummary {
    fn from_nusb(dev: &nusb::DeviceInfo) -> Self {
        Self {
            vendor_id: dev.vendor_id(),
            product_id: dev.product_id(),
            class: dev.class(),
            subclass: dev.subclass(),
            protocol: dev.protocol(),
            manufacturer: dev.manufacturer_string().map(str::to_owned),
            product: dev.product_string().map(str::to_owned),
            serial: dev.serial_number().map(str::to_owned),
            bus: dev.bus_id().to_owned(),
            ports: dev.port_chain().to_vec(),
            interfaces: dev
                .interfaces()
                .map(|i| InterfaceSummary {
                    class: i.class(),
                    subclass: i.subclass(),
                    protocol: i.protocol(),
                    name: i.interface_string().map(str::to_owned),
                })
                .collect(),
        }
    }

    /// The device's stable id.
    pub fn id(&self) -> DeviceId {
        match self.serial.as_deref().map(str::trim) {
            Some(serial) if !serial.is_empty() => DeviceId::from_serial(serial),
            _ => DeviceId::from_port(self.vendor_id, self.product_id, &self.bus, &self.ports),
        }
    }

    /// Whether this device is the one `id` names.
    pub fn matches(&self, id: &DeviceId) -> bool {
        match (id.serial(), self.serial.as_deref()) {
            (Some(wanted), Some(serial)) => wanted == serial.trim(),
            (Some(_), None) => false,
            (None, _) => self.id() == *id,
        }
    }

    /// The name shown for this device, e.g. "Pixel 8".
    pub fn display_name(&self) -> String {
        device_name(
            &vendor_name(self.manufacturer.as_deref()),
            self.product.as_deref(),
        )
    }

    /// The device as the UI sees it, or `None` if it isn't a phone.
    pub fn to_phone(&self) -> Option<PhoneDevice> {
        if self.vendor_id == APPLE_VENDOR_ID {
            return None;
        }
        let mode = classify(self)?;
        let vendor = vendor_name(self.manufacturer.as_deref());
        Some(PhoneDevice {
            id: self.id(),
            name: device_name(&vendor, self.product.as_deref()),
            vendor,
            vendor_id: self.vendor_id,
            product_id: self.product_id,
            mode,
        })
    }
}

/// Decide from the descriptors alone whether a device is a phone, and in
/// which USB mode. Never opens the device.
pub(crate) fn classify(dev: &UsbSummary) -> Option<UsbMode> {
    if is_still_image(dev.class, dev.subclass, dev.protocol) {
        return Some(UsbMode::FileTransfer);
    }
    let mut mode = None;
    for intf in &dev.interfaces {
        let name = intf.name.as_deref().map(str::trim).unwrap_or("");
        if name.eq_ignore_ascii_case("MTP") {
            // Android in "File transfer" mode (vendor class, named "MTP").
            return Some(UsbMode::FileTransfer);
        }
        if is_still_image(intf.class, intf.subclass, intf.protocol) {
            // Android names its PTP interface "PTP"; cameras and other MTP
            // devices with the standard class usually give no name or "MTP".
            let found = if name.eq_ignore_ascii_case("PTP") {
                UsbMode::PhotoTransfer
            } else {
                UsbMode::FileTransfer
            };
            mode = Some(match mode {
                Some(UsbMode::FileTransfer) => UsbMode::FileTransfer,
                _ => found,
            });
        } else if is_adb(intf) && mode.is_none() {
            mode = Some(UsbMode::NoFileTransfer);
        }
    }
    mode
}

fn is_still_image(class: u8, subclass: u8, protocol: u8) -> bool {
    class == CLASS_STILL_IMAGE && subclass == 0x01 && protocol == 0x01
}

fn is_adb(intf: &InterfaceSummary) -> bool {
    intf.class == CLASS_VENDOR && intf.subclass == ADB_SUBCLASS && intf.protocol == ADB_PROTOCOL
}

/// Tidy a USB string: underscores become spaces, runs of whitespace collapse.
fn tidy(s: &str) -> String {
    s.replace('_', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The manufacturer as people write it: "SAMSUNG" → "Samsung",
/// "motorola" → "Motorola"; short acronyms such as "HTC" stay.
pub(crate) fn vendor_name(manufacturer: Option<&str>) -> String {
    tidy(manufacturer.unwrap_or(""))
        .split(' ')
        .map(|word| {
            let letters_only = word.chars().all(|c| c.is_alphabetic());
            let all_upper = word.chars().all(|c| c.is_uppercase());
            let all_lower = word.chars().all(|c| c.is_lowercase());
            if letters_only && ((all_upper && word.chars().count() > 3) || all_lower) {
                let lower = word.to_lowercase();
                let mut chars = lower.chars();
                chars
                    .next()
                    .map(|first| first.to_uppercase().chain(chars).collect())
                    .unwrap_or_default()
            } else {
                word.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The name shown for a phone: the product string ("Pixel 8"), or
/// "<Vendor> phone" when the product string is missing or generic (Samsung
/// reports "SAMSUNG_Android").
pub(crate) fn device_name(vendor: &str, product: Option<&str>) -> String {
    let product = tidy(product.unwrap_or(""));
    let generic = product.is_empty()
        || product.eq_ignore_ascii_case("android")
        || product.eq_ignore_ascii_case("mtp")
        || product.eq_ignore_ascii_case(&format!("{vendor} android"));
    match (generic, vendor.is_empty()) {
        (false, _) => product,
        (true, false) => tf!("{vendor} phone"),
        (true, true) => tr("Phone").to_owned(),
    }
}

/// Every USB device, summarised. Reads the registry only.
pub(crate) fn usb_devices() -> Vec<UsbSummary> {
    use nusb::MaybeFuture;
    match nusb::list_devices().wait() {
        Ok(devices) => devices.map(|d| UsbSummary::from_nusb(&d)).collect(),
        Err(err) => {
            log::warn!("listing USB devices failed: {err}");
            Vec::new()
        }
    }
}

/// List the phones connected over USB, without opening them.
///
/// Cheap enough to call every couple of seconds. Phones in "File transfer"
/// or "Transfer photos" mode are listed, and so are Android phones that are
/// plugged in without file access but with USB debugging enabled
/// ([`UsbMode::NoFileTransfer`]), so the UI can tell the user what to change.
/// Returns an empty list when nothing is connected or USB can't be read.
pub fn list_devices() -> Vec<PhoneDevice> {
    usb_devices()
        .iter()
        .filter_map(UsbSummary::to_phone)
        .collect()
}

/// Find the USB device `id` names, phone or not.
pub(crate) fn find_usb(id: &DeviceId) -> Option<UsbSummary> {
    usb_devices().into_iter().find(|d| d.matches(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn intf(class: u8, subclass: u8, protocol: u8, name: Option<&str>) -> InterfaceSummary {
        InterfaceSummary {
            class,
            subclass,
            protocol,
            name: name.map(str::to_owned),
        }
    }

    fn pixel(interfaces: Vec<InterfaceSummary>) -> UsbSummary {
        UsbSummary {
            vendor_id: 0x18D1,
            product_id: 0x4EE1,
            class: 0,
            subclass: 0,
            protocol: 0,
            manufacturer: Some("Google".into()),
            product: Some("Pixel 8".into()),
            serial: Some("35121FDH2000ZR".into()),
            bus: "02".into(),
            ports: vec![1, 3],
            interfaces,
        }
    }

    const ADB: (u8, u8, u8) = (0xFF, 0x42, 0x01);

    #[test]
    fn android_file_transfer_is_found_by_interface_name() {
        let dev = pixel(vec![intf(0xFF, 0xFF, 0x00, Some("MTP"))]);
        assert_eq!(classify(&dev), Some(UsbMode::FileTransfer));
        let with_adb = pixel(vec![
            intf(0xFF, 0xFF, 0x00, Some("MTP")),
            intf(ADB.0, ADB.1, ADB.2, Some("ADB Interface")),
        ]);
        assert_eq!(classify(&with_adb), Some(UsbMode::FileTransfer));
    }

    #[test]
    fn android_photo_transfer_is_ptp() {
        let dev = pixel(vec![intf(0x06, 0x01, 0x01, Some("PTP"))]);
        assert_eq!(classify(&dev), Some(UsbMode::PhotoTransfer));
    }

    #[test]
    fn standard_still_image_class_counts_as_file_transfer() {
        assert_eq!(
            classify(&pixel(vec![intf(0x06, 0x01, 0x01, None)])),
            Some(UsbMode::FileTransfer)
        );
        let mut camera = pixel(vec![]);
        (camera.class, camera.subclass, camera.protocol) = (0x06, 0x01, 0x01);
        assert_eq!(classify(&camera), Some(UsbMode::FileTransfer));
    }

    #[test]
    fn adb_only_means_no_file_transfer() {
        let dev = pixel(vec![intf(ADB.0, ADB.1, ADB.2, None)]);
        assert_eq!(classify(&dev), Some(UsbMode::NoFileTransfer));
        assert!(!UsbMode::NoFileTransfer.can_browse());
        assert!(UsbMode::PhotoTransfer.can_browse());
    }

    #[test]
    fn other_devices_are_not_phones() {
        let keyboard = pixel(vec![intf(0x03, 0x01, 0x01, Some("Keyboard"))]);
        assert_eq!(classify(&keyboard), None);
        assert_eq!(keyboard.to_phone(), None);
        let mut iphone = pixel(vec![intf(0x06, 0x01, 0x01, Some("PTP"))]);
        iphone.vendor_id = APPLE_VENDOR_ID;
        assert_eq!(iphone.to_phone(), None);
    }

    #[test]
    fn phone_device_from_summary() {
        let phone = pixel(vec![intf(0xFF, 0xFF, 0x00, Some("MTP"))])
            .to_phone()
            .unwrap();
        assert_eq!(phone.name, "Pixel 8");
        assert_eq!(phone.vendor, "Google");
        assert_eq!(phone.id, DeviceId::from_serial("35121FDH2000ZR"));
        assert_eq!(phone.id.as_str(), "serial:35121FDH2000ZR");
        assert_eq!(phone.mode, UsbMode::FileTransfer);
    }

    #[test]
    fn ids_prefer_the_serial_and_fall_back_to_the_port() {
        let mut dev = pixel(vec![]);
        assert_eq!(dev.id().serial(), Some("35121FDH2000ZR"));
        assert!(dev.matches(&DeviceId::new("serial:35121FDH2000ZR")));
        assert!(!dev.matches(&DeviceId::new("serial:OTHER")));

        dev.serial = Some("   ".into());
        let id = dev.id();
        assert_eq!(id.as_str(), "port:18d1:4ee1:02-1.3");
        assert_eq!(id.serial(), None);
        assert_eq!(id.port(), Some((0x18D1, 0x4EE1, "02-1.3")));
        assert!(dev.matches(&id));
        dev.ports = vec![2];
        assert!(!dev.matches(&id));
        assert_eq!(DeviceId::from_serial("x").port(), None);
    }

    #[test]
    fn vendor_names_read_naturally() {
        assert_eq!(vendor_name(Some("SAMSUNG")), "Samsung");
        assert_eq!(vendor_name(Some("motorola")), "Motorola");
        assert_eq!(vendor_name(Some("Google")), "Google");
        assert_eq!(vendor_name(Some("HTC")), "HTC");
        assert_eq!(vendor_name(Some("OnePlus")), "OnePlus");
        assert_eq!(vendor_name(Some("  Fairphone_B.V. ")), "Fairphone B.V.");
        assert_eq!(vendor_name(None), "");
    }

    #[test]
    fn device_names_avoid_generic_product_strings() {
        assert_eq!(device_name("Google", Some("Pixel 8")), "Pixel 8");
        assert_eq!(
            device_name("Samsung", Some("SAMSUNG_Android")),
            "Samsung phone"
        );
        assert_eq!(device_name("Xiaomi", Some("Android")), "Xiaomi phone");
        assert_eq!(device_name("Xiaomi", None), "Xiaomi phone");
        assert_eq!(device_name("", Some("  ")), "Phone");
        assert_eq!(device_name("Sony", Some("Xperia_10 V")), "Xperia 10 V");
    }

    #[test]
    fn listing_without_a_phone_is_empty() {
        // No phone is attached on the build machines; this must not panic,
        // open anything, or take long.
        let phones = list_devices();
        assert!(phones.iter().all(|p| !p.name.is_empty()));
    }
}
