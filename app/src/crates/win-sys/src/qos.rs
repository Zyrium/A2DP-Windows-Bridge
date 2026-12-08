//! The process's power throttling (Windows' quality of service).
//!
//! Windows decides how fast each process may run. A process it takes for
//! background work gets a low quality of service: on a CPU with performance
//! and efficiency cores, its normal-priority threads then wait for a core
//! although the PC is idle. The Windows service is such a process (session
//! 0, no window): on a Core i9-13900K its USB completion callbacks and
//! reader threads waited 50 to 130 ms at a time, the controller ran out of
//! audio, and 1 to 5 % of the LDAC packets were dropped as stale. The same
//! core in the user's session ran without a single drop.
//!
//! [`run_at_full_speed`] tells Windows not to throttle this process
//! (ProcessPowerThrottling with the control bits set and the state bits
//! clear), which also keeps the timer resolution it asks for.

use windows::Win32::System::Threading::{
    GetCurrentProcess, GetProcessInformation, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
    PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetProcessInformation,
};

/// The throttling kinds this process opts out of
const CONTROL: u32 = PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION;

const STATE_SIZE: u32 = std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32;

/// Opts the calling process out of Windows' power throttling, for as long
/// as it runs. Windows 10 before 1709 does not know the call, and Windows
/// 10 does not know the timer bit: the execution speed alone is tried then.
pub fn run_at_full_speed() -> windows::core::Result<()> {
    set(CONTROL).or_else(|_| set(PROCESS_POWER_THROTTLING_EXECUTION_SPEED))
}

fn set(control: u32) -> windows::core::Result<()> {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: control,
        StateMask: 0,
    };
    // SAFETY: `state` is a PROCESS_POWER_THROTTLING_STATE of STATE_SIZE
    // bytes that outlives the call; the pseudo handle needs no closing.
    unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            std::ptr::from_ref(&state).cast(),
            STATE_SIZE,
        )
    }
}

/// (control bits, state bits) as set for the calling process; (0, 0) while
/// Windows decides by itself
pub fn power_throttling() -> windows::core::Result<(u32, u32)> {
    let mut state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: 0,
        StateMask: 0,
    };
    // SAFETY: as in `set`; Windows writes at most STATE_SIZE bytes.
    unsafe {
        GetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            std::ptr::from_mut(&mut state).cast(),
            STATE_SIZE,
        )?;
    }
    Ok((state.ControlMask, state.StateMask))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_process_opts_out_and_windows_keeps_it() {
        run_at_full_speed().expect("ProcessPowerThrottling is set");
        let (control, state) = power_throttling().expect("ProcessPowerThrottling is read");
        assert_ne!(control & PROCESS_POWER_THROTTLING_EXECUTION_SPEED, 0, "the execution speed is under our control");
        assert_eq!(state, 0, "nothing is throttled");
    }
}
