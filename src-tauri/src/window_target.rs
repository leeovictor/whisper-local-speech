use std::time::Duration;

use thiserror::Error;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow,
};

#[derive(Debug, Clone)]
pub struct WindowTarget {
    pub hwnd: isize,
    pub pid: u32,
    pub thread_id: u32,
}

#[derive(Error, Debug)]
pub enum WindowTargetError {
    #[error("sem janela foreground")]
    NoForeground,
    #[error("UIPI: janela alvo é elevada")]
    Elevated,
    #[error("falha Win32: {0}")]
    Win32(String),
}

pub fn capture_foreground() -> Result<WindowTarget, WindowTargetError> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return Err(WindowTargetError::NoForeground);
        }
        let mut pid: u32 = 0;
        let thread_id = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        Ok(WindowTarget {
            hwnd: hwnd.0 as isize,
            pid,
            thread_id,
        })
    }
}

pub fn is_currently_foreground(target: &WindowTarget) -> bool {
    unsafe {
        let current = GetForegroundWindow();
        current.0 as isize == target.hwnd
    }
}

pub fn restore_focus(target: &WindowTarget) -> Result<(), WindowTargetError> {
    if is_currently_foreground(target) {
        return Ok(());
    }
    unsafe {
        let hwnd = HWND(target.hwnd as *mut core::ffi::c_void);
        keybd_event(VK_MENU.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        if SetForegroundWindow(hwnd).as_bool() {
            std::thread::sleep(Duration::from_millis(50));
            Ok(())
        } else {
            Err(WindowTargetError::Win32("SetForegroundWindow falhou".into()))
        }
    }
}

pub fn check_uipi(target: &WindowTarget) -> Result<(), WindowTargetError> {
    unsafe {
        let self_level = get_integrity_level(GetCurrentProcess())?;
        let target_handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            target.pid,
        )
        .map_err(|_| {
            WindowTargetError::Win32(
                "não foi possível abrir o processo alvo (possível processo elevado)".into(),
            )
        })?;
        let target_level = get_integrity_level(target_handle);
        let _ = CloseHandle(target_handle);
        let target_level = target_level?;
        if target_level > self_level {
            return Err(WindowTargetError::Elevated);
        }
        Ok(())
    }
}

unsafe fn get_integrity_level(handle: HANDLE) -> Result<u32, WindowTargetError> {
    let mut token_handle = HANDLE::default();
    OpenProcessToken(handle, TOKEN_QUERY, &mut token_handle).map_err(|e| {
        WindowTargetError::Win32(format!("OpenProcessToken: {}", e))
    })?;

    let mut len = 0u32;
    let mut buf = vec![0u8; 256];
    let result = GetTokenInformation(
        token_handle,
        TokenIntegrityLevel,
        Some(buf.as_mut_ptr() as *mut _),
        256,
        &mut len,
    );
    let _ = CloseHandle(token_handle);
    result.map_err(|e| WindowTargetError::Win32(format!("GetTokenInformation: {}", e)))?;

    let label = &*(buf.as_ptr() as *const TOKEN_MANDATORY_LABEL);
    let sid = label.Label.Sid;
    if sid.0.is_null() {
        return Ok(0);
    }
    let count = *GetSidSubAuthorityCount(sid);
    if count == 0 {
        return Ok(0);
    }
    let value = *GetSidSubAuthority(sid, (count - 1) as u32);
    Ok(value)
}