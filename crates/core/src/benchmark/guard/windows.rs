//! Basic process information avoids the CPU-heavy thread/timing synchronization
//! of Tool Help snapshots. Older Windows uses Tool Help with a slower poll rate.
use super::Process;
use std::{ffi::c_void, io};

#[repr(C)]
#[derive(Clone, Copy)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *const u16,
}

// SYSTEM_BASICPROCESS_INFORMATION, documented by Microsoft:
// https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntquerysysteminformation
#[repr(C)]
#[derive(Clone, Copy)]
struct Entry {
    next: u32,
    pid: usize,
    parent: usize,
    sequence: u64,
    image: UnicodeString,
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(
        class: u32,
        buffer: *mut c_void,
        length: u32,
        returned: *mut u32,
    ) -> i32;
}

// SYSTEM_INFORMATION_CLASS value from phnt's ntexapi.h.
const BASIC_PROCESS_INFORMATION: u32 = 252;
const MAX_BYTES: usize = 16 * 1024 * 1024;

pub(super) fn processes() -> io::Result<Vec<Process>> {
    let mut buffer = vec![0u64; 64 * 1024 / 8];
    for _ in 0..8 {
        let mut returned = 0;
        // SAFETY: aligned writable buffer, byte count within u32; API never
        // writes beyond the supplied count. Pointers in the result are checked.
        let status = unsafe {
            NtQuerySystemInformation(
                BASIC_PROCESS_INFORMATION,
                buffer.as_mut_ptr().cast(),
                (buffer.len() * 8) as u32,
                &mut returned,
            )
        };
        match status as u32 {
            0 => {
                let length = returned as usize;
                if length == 0 || length > buffer.len() * 8 {
                    return Err(io::Error::other("Invalid basic process buffer length"));
                }
                // SAFETY: initialized allocation, bounded by its byte length.
                let bytes =
                    unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), length) };
                return parse(bytes);
            }
            // Invalid information class / not implemented / not supported.
            0xc000_0003 | 0xc000_0002 | 0xc000_00bb => return super::toolhelp(),
            0xc000_0004 => {
                let length = (returned as usize).max(buffer.len() * 16);
                if length > MAX_BYTES {
                    return Err(io::Error::other("Process list exceeds audit limit"));
                }
                buffer.resize(length.div_ceil(8), 0);
            }
            _ => {
                return Err(io::Error::other(format!(
                    "Process query failed: NTSTATUS {status:#x}"
                )));
            }
        }
    }
    Err(io::Error::other("Process list kept changing during audit"))
}

fn parse(bytes: &[u8]) -> io::Result<Vec<Process>> {
    let mut processes = Vec::new();
    let mut offset = 0usize;
    loop {
        let entry_bytes = bytes
            .get(offset..offset + std::mem::size_of::<Entry>())
            .ok_or_else(|| io::Error::other("Truncated process entry"))?;
        // SAFETY: enough initialized bytes, integers/raw pointers admit all bit
        // patterns, unaligned read. Never dereference the returned image pointer.
        let entry = unsafe { entry_bytes.as_ptr().cast::<Entry>().read_unaligned() };
        let name = if entry.image.length == 0 {
            String::new()
        } else {
            if entry.image.length % 2 != 0 || entry.image.length > entry.image.maximum_length {
                return Err(io::Error::other("Invalid process name length"));
            }
            let start = (entry.image.buffer as usize)
                .checked_sub(bytes.as_ptr() as usize)
                .ok_or_else(|| io::Error::other("Process name points outside buffer"))?;
            let end = start
                .checked_add(entry.image.length as usize)
                .ok_or_else(|| io::Error::other("Process name offset overflow"))?;
            let name = bytes
                .get(start..end)
                .ok_or_else(|| io::Error::other("Process name points outside buffer"))?;
            let units: Vec<_> = name
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_ne_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16_lossy(&units)
        };
        processes.push(Process {
            pid: u32::try_from(entry.pid).map_err(io::Error::other)?,
            parent: u32::try_from(entry.parent).map_err(io::Error::other)?,
            name,
        });
        if entry.next == 0 {
            break;
        }
        if (entry.next as usize) < std::mem::size_of::<Entry>() {
            return Err(io::Error::other("Process entries overlap"));
        }
        offset = offset
            .checked_add(entry.next as usize)
            .ok_or_else(|| io::Error::other("Process entry offset overflow"))?;
        if offset >= bytes.len() {
            return Err(io::Error::other("Process entry exceeds buffer"));
        }
    }
    Ok(processes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_parent_and_name_agree_with_toolhelp() {
        let basic = processes().unwrap();
        let old = super::super::toolhelp().unwrap();
        let pid = std::process::id();
        let basic = basic.iter().find(|p| p.pid == pid).unwrap();
        let old = old.iter().find(|p| p.pid == pid).unwrap();
        assert_eq!(basic.parent, old.parent);
        assert_eq!(basic.name, old.name);
    }

    fn entry_buffer(next: u32, length: u16, pointer: usize) -> Vec<u8> {
        let mut buffer = vec![0; std::mem::size_of::<Entry>()];
        let fields = [
            (
                std::mem::offset_of!(Entry, next),
                next.to_ne_bytes().to_vec(),
            ),
            (
                std::mem::offset_of!(Entry, pid),
                42usize.to_ne_bytes().to_vec(),
            ),
            (
                std::mem::offset_of!(Entry, parent),
                1usize.to_ne_bytes().to_vec(),
            ),
            (
                std::mem::offset_of!(Entry, image) + std::mem::offset_of!(UnicodeString, length),
                length.to_ne_bytes().to_vec(),
            ),
            (
                std::mem::offset_of!(Entry, image)
                    + std::mem::offset_of!(UnicodeString, maximum_length),
                length.to_ne_bytes().to_vec(),
            ),
            (
                std::mem::offset_of!(Entry, image) + std::mem::offset_of!(UnicodeString, buffer),
                pointer.to_ne_bytes().to_vec(),
            ),
        ];
        for (offset, bytes) in fields {
            buffer[offset..offset + bytes.len()].copy_from_slice(&bytes);
        }
        buffer
    }

    #[test]
    fn rejects_truncated_overlapping_or_out_of_bounds_process_entries() {
        assert!(parse(&[0; 2]).is_err());
        assert!(parse(&entry_buffer(1, 0, 0)).is_err());
        assert!(parse(&entry_buffer(4096, 0, 0)).is_err());
        assert!(parse(&entry_buffer(0, 3, 0)).is_err());
        assert!(parse(&entry_buffer(0, 4, 1)).is_err());
        let parsed = parse(&entry_buffer(0, 0, 0)).unwrap();
        assert_eq!(parsed[0].pid, 42);
        assert_eq!(parsed[0].parent, 1);
    }
}
