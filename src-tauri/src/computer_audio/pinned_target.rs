//! Windows background delivery through UI Automation, without changing focus.

use std::cell::RefCell;
use std::sync::{mpsc, Arc};

use windows::core::BSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationValuePattern,
    UIA_EditControlTypeId, UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetClassNameW, GetMessageW, PeekMessageW, PostThreadMessageW,
    SendMessageTimeoutW, SetWindowsHookExW, UnhookWindowsHookEx, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE,
    SMTO_ABORTIFHUNG, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_QUIT,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

use super::{send, CaptureSession, Ordering, TypingTargetStatus, Update, RUNNING};
use tauri::AppHandle;

enum Message {
    Click(POINT),
    Text(String),
}

thread_local! {
    static CLICKS: RefCell<Option<mpsc::Sender<Message>>> = const { RefCell::new(None) };
}

unsafe extern "system" fn mouse_hook(code: i32, event: WPARAM, data: LPARAM) -> LRESULT {
    if code == 0 && event.0 == WM_LBUTTONDOWN as usize {
        let point = unsafe { (*(data.0 as *const MSLLHOOKSTRUCT)).pt };
        CLICKS.with_borrow(|sender| {
            if let Some(sender) = sender {
                let _ = sender.send(Message::Click(point));
            }
        });
    }
    unsafe { CallNextHookEx(None, code, event, data) }
}

struct ClickHook(u32);

impl ClickHook {
    fn start(sender: mpsc::Sender<Message>) -> Option<Self> {
        let (ready, started) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let mut message = MSG::default();
            // Create the queue before publishing the thread ID to the owner.
            let _ = PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE);
            let Ok(module) = GetModuleHandleW(None) else {
                return;
            };
            CLICKS.with_borrow_mut(|slot| *slot = Some(sender));
            let Ok(hook) =
                SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), Some(HINSTANCE(module.0)), 0)
            else {
                return;
            };
            if ready.send(GetCurrentThreadId()).is_ok() {
                while GetMessageW(&mut message, None, 0, 0).0 > 0 {}
            }
            let _ = UnhookWindowsHookEx(hook);
        });
        started.recv().ok().map(Self)
    }
}

impl Drop for ClickHook {
    fn drop(&mut self) {
        let _ = unsafe { PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

pub(super) struct PinnedTarget(mpsc::Sender<Message>);

impl PinnedTarget {
    pub(super) fn start(app: AppHandle, session: Arc<CaptureSession>) -> Self {
        let (sender, messages) = mpsc::channel();
        // Install before model preparation so the user can choose a field while it loads.
        let hook = ClickHook::start(sender.clone());
        std::thread::spawn(move || {
            let update = |status| {
                if let Ok(running) = RUNNING.lock() {
                    if running
                        .as_ref()
                        .is_some_and(|current| Arc::ptr_eq(current, &session))
                    {
                        send(
                            &app,
                            Update {
                                typing_target: Some(status),
                                ..Default::default()
                            },
                        );
                    }
                }
            };
            let Some(hook) = hook else {
                update(TypingTargetStatus::Unavailable);
                return;
            };
            if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
                update(TypingTargetStatus::Unavailable);
                return;
            }
            struct ComApartment;
            impl Drop for ComApartment {
                fn drop(&mut self) {
                    unsafe { CoUninitialize() };
                }
            }
            let _com = ComApartment;
            let Ok(automation) = (unsafe {
                CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            }) else {
                update(TypingTargetStatus::Unavailable);
                return;
            };
            let mut pending_text = String::new();
            let field = {
                let _hook = hook;
                update(TypingTargetStatus::Waiting);
                loop {
                    if session.stopped.load(Ordering::Acquire) {
                        return;
                    }
                    match messages.recv_timeout(std::time::Duration::from_millis(100)) {
                        Ok(Message::Click(point)) => {
                            if let Some(field) = field_at(&automation, point) {
                                break field;
                            }
                        }
                        Ok(Message::Text(text)) => append_phrase(&mut pending_text, &text),
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
            };
            if session.stopped.load(Ordering::Acquire) {
                return;
            }
            if !pending_text.is_empty() && append(&automation, &field, &pending_text).is_none() {
                update(TypingTargetStatus::Unavailable);
                return;
            }
            update(TypingTargetStatus::Locked);
            for message in messages {
                if let Message::Text(text) = message {
                    if append(&automation, &field, &text).is_none() {
                        update(TypingTargetStatus::Unavailable);
                        return;
                    }
                }
            }
        });
        Self(sender)
    }

    pub(super) fn append(&self, text: &str) {
        let _ = self.0.send(Message::Text(text.to_owned()));
    }
}

fn field_at(automation: &IUIAutomation, point: POINT) -> Option<IUIAutomationElement> {
    unsafe {
        let mut element = automation.ElementFromPoint(point).ok()?;
        let walker = automation.RawViewWalker().ok()?;
        // Some providers expose the text under the pointer as a child of the field.
        for _ in 0..8 {
            if element.CurrentProcessId().ok()? as u32 == std::process::id() {
                return None;
            }
            if element.CurrentControlType().ok()? == UIA_EditControlTypeId {
                return writable_value(&element).map(|_| element);
            }
            element = walker.GetParentElement(&element).ok()?;
        }
        None
    }
}

fn writable_value(field: &IUIAutomationElement) -> Option<IUIAutomationValuePattern> {
    unsafe {
        if field.CurrentIsPassword().ok()?.as_bool() || !field.CurrentIsEnabled().ok()?.as_bool() {
            return None;
        }
        let value = field
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .ok()?;
        (!value.CurrentIsReadOnly().ok()?.as_bool()).then_some(value)
    }
}

fn append(automation: &IUIAutomation, field: &IUIAutomationElement, phrase: &str) -> Option<()> {
    let pattern = writable_value(field)?;
    unsafe {
        let current = pattern.CurrentValue().ok()?;
        let mut value = current.to_string();
        if let Ok(window) = field.CurrentNativeWindowHandle() {
            let mut name = [0; 128];
            let size = GetClassNameW(window, &mut name);
            if size > 0 {
                let class = String::from_utf16_lossy(&name[..size as usize]);
                if class == "Edit" || class.starts_with("WindowsForms10.EDIT.") {
                    let end = value.len();
                    append_phrase(&mut value, phrase);
                    return append_native_edit(window, current.len(), &value[end..]);
                }
            }
        }
        append_phrase(&mut value, phrase);
        // Browser providers may focus the field as part of SetValue. Restore
        // the prior focus only when the provider moved it and the user did not.
        let foreground = GetForegroundWindow();
        let last_input = last_input_tick();
        let previous = automation.GetFocusedElement().ok().filter(|previous| {
            automation
                .CompareElements(previous, field)
                .is_ok_and(|same| !same.as_bool())
        });
        let result = pattern.SetValue(&BSTR::from(value)).ok();
        if let Some(previous) = previous {
            if last_input.is_some()
                && last_input == last_input_tick()
                && automation.GetFocusedElement().is_ok_and(|focused| {
                    automation
                        .CompareElements(&focused, field)
                        .is_ok_and(|same| same.as_bool())
                })
            {
                if foreground != GetForegroundWindow() {
                    let _ = SetForegroundWindow(foreground);
                }
                let _ = previous.SetFocus();
            }
        }
        result
    }
}

fn last_input_tick() -> Option<u32> {
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetLastInputInfo(&mut info) }
        .as_bool()
        .then_some(info.dwTime)
}

fn append_native_edit(window: HWND, end: usize, text: &str) -> Option<()> {
    // The Windows edit UIA provider focuses its control on SetValue. Send
    // these system edit messages directly to keep the current field focused.
    const EM_SETSEL: u32 = 0x00B1;
    const EM_REPLACESEL: u32 = 0x00C2;
    let text = BSTR::from(text);
    unsafe {
        let selected = SendMessageTimeoutW(
            window,
            EM_SETSEL,
            WPARAM(end),
            LPARAM(end as isize),
            SMTO_ABORTIFHUNG,
            500,
            None,
        );
        if selected.0 == 0 {
            return None;
        }
        let replaced = SendMessageTimeoutW(
            window,
            EM_REPLACESEL,
            WPARAM(1),
            LPARAM(text.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            500,
            None,
        );
        (replaced.0 != 0).then_some(())
    }
}

fn append_phrase(value: &mut String, phrase: &str) {
    if !value.is_empty() && !value.ends_with(char::is_whitespace) {
        value.push(' ');
    }
    value.push_str(phrase);
}
