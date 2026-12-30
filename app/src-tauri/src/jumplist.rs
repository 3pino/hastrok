//! The tasks Windows shows on a right click of the app's icon in the taskbar and the Start menu.

use windows::{
    core::{Interface, HSTRING},
    Win32::{
        Storage::EnhancedStorage::PKEY_Title,
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, StructuredStorage::PROPVARIANT,
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
        },
        UI::Shell::{
            Common::{IObjectArray, IObjectCollection},
            DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW,
            PropertiesSystem::IPropertyStore,
            SetCurrentProcessExplicitAppUserModelID, ShellLink,
        },
    },
};

/// The installer gives the app's shortcuts this id too, so that the window and the tasks belong to them. To be
/// called before there is a window.
pub fn set_app_id(id: &str) {
    if let Err(error) = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) } {
        eprintln!("failed to set the app id: {error}");
    }
}

/// Each task starts this program with its argument.
unsafe fn build(id: &str, tasks: &[(&str, &str)]) -> windows::core::Result<()> {
    let exe = HSTRING::from(std::env::current_exe()?.as_os_str());
    let list: ICustomDestinationList =
        CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
    list.SetAppID(&HSTRING::from(id))?;
    let mut slots = 0;
    let _removed: IObjectArray = list.BeginList(&mut slots)?;
    let collection: IObjectCollection =
        CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
    for (title, argument) in tasks {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&exe)?;
        link.SetArguments(&HSTRING::from(*argument))?;
        link.SetIconLocation(&exe, 0)?;
        let properties: IPropertyStore = link.cast()?;
        properties.SetValue(&PKEY_Title, &PROPVARIANT::from(*title))?;
        properties.Commit()?;
        collection.AddObject(&link)?;
    }
    list.AddUserTasks(&collection)?;
    list.CommitList()
}

/// Set the tasks, on a thread of its own so that the start does not wait for the shell.
pub fn set(id: String, tasks: &'static [(&str, &str)]) {
    std::thread::spawn(move || unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        if let Err(error) = build(&id, tasks) {
            eprintln!("failed to set the tasks of the taskbar: {error}");
        }
        if initialized {
            CoUninitialize();
        }
    });
}
