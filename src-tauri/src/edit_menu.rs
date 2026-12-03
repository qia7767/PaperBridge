//! Keep native text editing behavior, selection, undo and clipboard handling.
//! Filter WebView2's menu rather than emulating paste/undo with JavaScript.
//! https://learn.microsoft.com/microsoft-edge/webview2/how-to/context-menus
use webview2_com::{
    take_pwstr, ContextMenuRequestedEventHandler,
    Microsoft::Web::WebView2::Win32::{
        ICoreWebView2_11, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
    },
};
use windows_core::{Interface, PWSTR};

fn edit_command(name: &str) -> bool {
    matches!(
        name,
        "undo"
            | "redo"
            | "cut"
            | "copy"
            | "paste"
            | "pasteAndMatchStyle"
            | "pasteAsPlainText"
            | "selectAll"
    )
}

pub fn install(window: &tauri::WebviewWindow) {
    // Called once when each result webview is created. WebView2 owns the event
    // handler until that webview is destroyed; no per-click IPC is needed.
    let _ = window.with_webview(|view| unsafe {
        let install = || -> windows_core::Result<()> {
            let core: ICoreWebView2_11 = view.controller().CoreWebView2()?.cast()?;
            let handler = ContextMenuRequestedEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let items = args.MenuItems()?;
                let mut count = 0;
                items.Count(&mut count)?;
                for index in (0..count).rev() {
                    let item = items.GetValueAtIndex(index)?;
                    let mut kind = COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND;
                    item.Kind(&mut kind)?;
                    let mut name = PWSTR::null();
                    let result = item.Name(&mut name);
                    let name = take_pwstr(name);
                    result?;
                    if kind != COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND || !edit_command(&name) {
                        items.RemoveValueAtIndex(index)?;
                    }
                }
                items.Count(&mut count)?;
                if count == 0 {
                    args.SetHandled(true)?;
                }
                Ok(())
            }));
            let mut token = 0;
            core.add_ContextMenuRequested(&handler, &mut token)
        };
        if let Err(error) = install() {
            eprintln!("Unable to filter the text editing menu: {error}");
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeps_native_editing_and_removes_browser_and_os_tools() {
        for name in [
            "undo",
            "redo",
            "cut",
            "copy",
            "paste",
            "pasteAndMatchStyle",
            "pasteAsPlainText",
            "selectAll",
        ] {
            assert!(super::edit_command(name), "{name}");
        }
        for name in [
            "emoji",
            "writingDirection",
            "moreTools",
            "inspect",
            "reload",
            "back",
            "searchWeb",
            "spellCheck",
            "custom",
            "extension",
            "",
        ] {
            assert!(!super::edit_command(name), "{name}");
        }
    }
}
