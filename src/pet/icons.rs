//! Read-only map of the desktop icons (names, kinds, where they sit) and the Recycle Bin's fullness.
//! Only reads through the shell's view of the desktop; nothing is changed.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::SystemServices::SFGAO_FOLDER;
use windows::Win32::UI::Shell::Common::*;
use windows::Win32::UI::Shell::*;

#[derive(Debug, Clone, PartialEq)]
pub enum Kind { Bin, ThisPc, Folder, File(String) }

#[derive(Debug, Clone, PartialEq)]
pub struct DesktopItem { pub name: String, pub kind: Kind, /// virtual-screen pixels
    pub rect: RECT }

const BIN: &str = "::{645FF040-5081-101B-9F08-00AA002F954E}";
const THIS_PC: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";

/// Item kind from its parsing name and folder flag.
pub fn kind_of(parsing: &str, folder: bool) -> Kind {
    let p = parsing.to_ascii_uppercase();
    if p.ends_with(BIN) { return Kind::Bin; }
    if p.ends_with(THIS_PC) { return Kind::ThisPc; }
    let ext = parsing.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    if folder && !matches!(ext.as_str(), "zip" | "cab") { return Kind::Folder; } // zip/cab are shell folders
    let file = parsing.rsplit('\\').next().unwrap_or(parsing);
    Kind::File(file.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default())
}

fn strret(folder: &IShellFolder, pidl: *const ITEMIDLIST, flags: SHGDNF) -> String {
    unsafe {
        let mut sr = STRRET::default();
        if folder.GetDisplayNameOf(pidl, flags, &mut sr).is_err() { return String::new(); }
        let mut p = PWSTR::null();
        if StrRetToStrW(&mut sr, Some(pidl), &mut p).is_err() { return String::new(); }
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

fn desktop_view() -> Result<IFolderView> {
    unsafe {
        let sw: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER)?;
        let loc = VARIANT::from(CSIDL_DESKTOP as i32);
        let mut hwnd = 0i32;
        let disp = sw.FindWindowSW(&loc, &VARIANT::default(), SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)?;
        let sp: IServiceProvider = disp.cast()?;
        let browser: IShellBrowser = sp.QueryService(&SID_STopLevelBrowser)?;
        browser.QueryActiveShellView()?.cast()
    }
}

/// Every icon on the desktop, in virtual-screen pixels. Hundreds of cross-process calls:
/// call it every few seconds, never per frame.
pub fn desktop_items() -> Result<Vec<DesktopItem>> {
    unsafe {
        let view = desktop_view()?;
        let folder: IShellFolder = view.GetFolder()?;
        let mut cell = POINT::default();
        view.GetSpacing(&mut cell)?;
        let origin = crate::monitors::virtual_origin();
        let list: IEnumIDList = view.Items(SVGIO_ALLVIEW)?;
        let mut out = Vec::new();
        loop {
            let mut one = [std::ptr::null_mut::<ITEMIDLIST>()];
            let mut got = 0u32;
            if list.Next(&mut one, Some(&mut got)) != S_OK || got == 0 { break; }
            let pidl = one[0];
            let pos = view.GetItemPosition(pidl);
            let mut attr = SFGAO_FOLDER.0;
            let folder_flag = folder.GetAttributesOf(&[pidl as *const _], &mut attr).is_ok() && attr & SFGAO_FOLDER.0 != 0;
            let name = strret(&folder, pidl, SHGDN_NORMAL);
            let parsing = strret(&folder, pidl, SHGDN_FORPARSING);
            CoTaskMemFree(Some(pidl as _));
            let Ok(p) = pos else { continue };
            let (x, y) = (p.x + origin.x, p.y + origin.y);
            out.push(DesktopItem { name, kind: kind_of(&parsing, folder_flag), rect: RECT { left: x, top: y, right: x + cell.x, bottom: y + cell.y } });
        }
        Ok(out)
    }
}

/// True when the Recycle Bin (all drives) holds anything.
pub fn bin_full() -> bool {
    let mut q = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut q).is_ok() && q.i64NumItems > 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kinds() {
        assert_eq!(kind_of("::{645FF040-5081-101B-9F08-00AA002F954E}", true), Kind::Bin);
        assert_eq!(kind_of("::{20d04fe0-3aea-1069-a2d8-08002b30309d}", true), Kind::ThisPc);
        assert_eq!(kind_of(r"C:\Users\x\Desktop\Reports", true), Kind::Folder);
        assert_eq!(kind_of(r"C:\Users\x\Desktop\cv.v2.PDF", false), Kind::File("pdf".into()));
        assert_eq!(kind_of(r"C:\Users\x\Desktop\README", false), Kind::File(String::new()));
        assert_eq!(kind_of(r"C:\Users\x\Desktop\nj-kit.zip", true), Kind::File("zip".into()));
    }
    /// Live: prints the real desktop (run with `cargo test live_desktop -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn live_desktop() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let t = std::time::Instant::now();
        let items = desktop_items().expect("desktop items");
        for _ in 0..3 { let t2 = std::time::Instant::now(); let _ = desktop_items(); let _ = bin_full(); println!("repeat: {:?}", t2.elapsed()); }
        println!("{} items in {:?}, bin full: {}", items.len(), t.elapsed(), bin_full());
        for i in &items { println!("{:?} {:?} {},{} {}x{}", i.name, i.kind, i.rect.left, i.rect.top, i.rect.right - i.rect.left, i.rect.bottom - i.rect.top); }
    }
}
