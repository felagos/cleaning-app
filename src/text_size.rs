//! Makes the text and the icons of the WinUI controls grow. They take their size from a resource of the application,
//! which the interface library does not let us change, so it is done through its COM interfaces.

use std::ffi::c_void;
use windows::Foundation::Collections::IMap;
use windows::Foundation::PropertyValue;
use windows::Win32::System::WinRT::{IActivationFactory, RoActivateInstance, RoGetActivationFactory};
use windows::core::{GUID, HRESULT, HSTRING, IInspectable, IInspectable_Vtbl, Interface, Result};

/// What grows, with its size when the text is at 100 %: the text, the icons and the room around them.
const SIZES: [(&str, f64); 9] = [
    ("ControlContentThemeFontSize", 14.0),
    ("ContentControlFontSize", 14.0),
    ("ToolTipContentThemeFontSize", 12.0),
    // Menu.
    ("NavigationViewItemOnLeftIconBoxHeight", 16.0),
    ("NavigationViewIconBoxWidth", 40.0),
    ("NavigationViewItemOnLeftMinHeight", 36.0),
    ("NavigationViewSelectionIndicatorHeight", 16.0),
    ("NavigationViewCompactPaneLength", 48.0),
    ("AutoSuggestBoxIconFontSize", 12.0),
];
/// The arrow of the lists has a fixed size. With larger text it is hidden, and `ui::choices` draws one.
const ARROW: [&str; 4] = [
    "ComboBoxDropDownGlyphForeground",
    "ComboBoxDropDownGlyphForegroundDisabled",
    "ComboBoxDropDownGlyphForegroundFocused",
    "ComboBoxDropDownGlyphForegroundFocusedPressed",
];
/// Room for a dialog. It grows less than the text, so that it fits in the window.
const DIALOG_WIDTH: (&str, f64) = ("ContentDialogMaxWidth", 548.0);

// From the published interface of WinUI 3. The first method of each one is all that is needed:
// `IApplicationStatics::Current` and `IApplication::Resources`.
const APPLICATION_STATICS: GUID = GUID::from_u128(0x4e0d09f5_4358_512c_a987_503b52848e95);
const APPLICATION: GUID = GUID::from_u128(0x06a8f4e7_1146_55af_820d_ebd55643b021);

#[repr(C)]
struct FirstGetter {
    base: IInspectable_Vtbl,
    get: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

/// # Safety
/// The first method of that interface must be a getter that returns an object.
unsafe fn first_property(object: &IInspectable, interface: &GUID) -> Result<IInspectable> {
    // SAFETY: Windows checks the interface before handing it over, and both references are released
    // when their owners are dropped.
    unsafe {
        let mut raw = std::ptr::null_mut();
        object.query(interface, &mut raw).ok()?;
        let owner = IInspectable::from_raw(raw);
        let methods = *raw.cast::<*const FirstGetter>();
        let mut value = std::ptr::null_mut();
        ((*methods).get)(owner.as_raw(), &mut value).ok()?;
        if value.is_null() {
            return Err(windows::core::Error::empty());
        }
        Ok(IInspectable::from_raw(value))
    }
}

fn key(name: &str) -> Result<IInspectable> {
    PropertyValue::CreateString(&HSTRING::from(name))?.cast()
}

/// Applies a text size, in percent. Controls take it when they are created, so those already on the
/// screen must be created again. It must be called from the thread of the window.
pub fn apply(percent: u32) -> Result<()> {
    let scale = f64::from(percent) / 100.0;
    // SAFETY: the interfaces are the ones declared above.
    let resources: IMap<IInspectable, IInspectable> = unsafe {
        let factory: IActivationFactory = RoGetActivationFactory(&HSTRING::from("Microsoft.UI.Xaml.Application"))?;
        let application = first_property(&factory.cast()?, &APPLICATION_STATICS)?;
        first_property(&application, &APPLICATION)?.cast()?
    };
    let sizes = SIZES.into_iter().map(|(name, size)| (name, size * scale));
    for (name, value) in sizes.chain([(DIALOG_WIDTH.0, DIALOG_WIDTH.1 * scale.min(1.5))]) {
        resources.Insert(&key(name)?, &PropertyValue::CreateDouble(value)?.cast::<IInspectable>()?)?;
    }
    for name in ARROW {
        let name = key(name)?;
        if percent > 100 {
            // SAFETY: a new object, owned from here on. A brush without a color is transparent.
            let brush = unsafe { RoActivateInstance(&HSTRING::from("Microsoft.UI.Xaml.Media.SolidColorBrush"))? };
            resources.Insert(&name, &brush)?;
        } else if resources.HasKey(&name)? {
            resources.Remove(&name)?;
        }
    }
    Ok(())
}
