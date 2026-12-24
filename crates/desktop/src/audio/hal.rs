//! What CoreAudio's HAL says of the output device a stream is on (the
//! system's default, or the one the player chose): its latency and its
//! output stream's, the part of the path after a frame reaches the device
//! that cpal leaves out or counts wrongly (`super::clock`'s doc). Read on
//! the main thread (property reads are not for the audio thread), about
//! once a second, so a device the system switches to (headphones plugged
//! in) is followed.

use super::outputs::On;

/// An output device's latencies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Latency {
    /// Device latency plus its first output stream's, in frames at
    /// `rate`.
    pub frames: u32,
    pub rate: f64,
    /// The safety offset and I/O buffer, frames, for the record.
    pub safety: u32,
    pub buffer: u32,
}

impl Latency {
    pub fn nanos(&self) -> i64 {
        (f64::from(self.frames) / self.rate.max(1.0) * 1e9).round() as i64
    }

    /// `frames` of this device's, milliseconds.
    pub fn ms(&self, frames: u32) -> f64 {
        f64::from(frames) / self.rate.max(1.0) * 1000.0
    }
}

/// The latencies of the output `on` is, and never another's.
#[cfg(target_os = "macos")]
pub fn output_latency(on: &On) -> Option<Latency> {
    use objc2_core_audio::{
        AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress,
        kAudioDevicePropertyBufferFrameSize, kAudioDevicePropertyLatency,
        kAudioDevicePropertyNominalSampleRate, kAudioDevicePropertySafetyOffset,
        kAudioDevicePropertyStreams, kAudioHardwarePropertyDefaultOutputDevice,
        kAudioHardwarePropertyTranslateUIDToDevice, kAudioObjectPropertyElementMain,
        kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
        kAudioStreamPropertyLatency,
    };
    use objc2_foundation::NSString;
    use std::ffi::c_void;
    use std::ptr::NonNull;

    /// Reads a plain value (`u32`, `f64`, an array of ids) into `out`;
    /// the bytes written, or `None` on an error.
    fn get<T: Copy>(
        object: AudioObjectID,
        selector: u32,
        scope: u32,
        out: &mut [T],
    ) -> Option<usize> {
        get_of(object, selector, scope, None, out)
    }

    /// [`get`], of the string `of` where the property asks for one.
    fn get_of<T: Copy>(
        object: AudioObjectID,
        selector: u32,
        scope: u32,
        of: Option<&NSString>,
        out: &mut [T],
    ) -> Option<usize> {
        let address = AudioObjectPropertyAddress {
            mSelector: selector,
            mScope: scope,
            mElement: kAudioObjectPropertyElementMain,
        };
        let mut size = std::mem::size_of_val(out) as u32;
        // The qualifier: a pointer to the string's reference.
        let string = of.map(std::ptr::from_ref);
        let (string_size, string) = match &string {
            Some(s) => (
                size_of_val(s) as u32,
                std::ptr::from_ref(s).cast::<c_void>(),
            ),
            None => (0, std::ptr::null()),
        };
        // SAFETY: `out` is valid for `size` bytes of plain data, the
        // property's documented type (UInt32, Float64 or AudioObjectIDs);
        // CoreAudio writes at most `size` bytes and says how many. The
        // qualifier, where the property takes one, is a CFString (an
        // NSString is one, toll-free bridged) that `of` keeps alive.
        let status = unsafe {
            AudioObjectGetPropertyData(
                object,
                NonNull::from(&address),
                string_size,
                string,
                NonNull::from(&mut size),
                NonNull::new(out.as_mut_ptr().cast::<c_void>())?,
            )
        };
        (status == 0).then_some(size as usize)
    }

    let system = kAudioObjectSystemObject as AudioObjectID;
    let global = kAudioObjectPropertyScopeGlobal;
    let mut device = [0u32];
    match on {
        On::Default => get(
            system,
            kAudioHardwarePropertyDefaultOutputDevice,
            global,
            &mut device,
        ),
        // Its id is cpal's: the host's name, then the device's UID.
        On::Chosen(id) => get_of(
            system,
            kAudioHardwarePropertyTranslateUIDToDevice,
            global,
            Some(&NSString::from_str(id.strip_prefix("coreaudio:")?)),
            &mut device,
        ),
    }?;
    // No such device (unplugged): none.
    let device = device[0];
    if device == 0 {
        return None;
    }
    let one = |selector, scope| {
        let mut v = [0u32];
        get(device, selector, scope, &mut v).map(|_| v[0])
    };
    let latency = one(kAudioDevicePropertyLatency, kAudioObjectPropertyScopeOutput)?;
    let safety = one(
        kAudioDevicePropertySafetyOffset,
        kAudioObjectPropertyScopeOutput,
    )
    .unwrap_or(0);
    let buffer = one(
        kAudioDevicePropertyBufferFrameSize,
        kAudioObjectPropertyScopeGlobal,
    )
    .unwrap_or(0);
    let mut rate = [0f64];
    get(
        device,
        kAudioDevicePropertyNominalSampleRate,
        kAudioObjectPropertyScopeGlobal,
        &mut rate,
    )?;
    let mut streams = [0u32; 16];
    let n = get(
        device,
        kAudioDevicePropertyStreams,
        kAudioObjectPropertyScopeOutput,
        &mut streams,
    )
    .unwrap_or(0)
        / 4;
    let stream = streams[..n]
        .first()
        .and_then(|&s| {
            let mut v = [0u32];
            get(
                s,
                kAudioStreamPropertyLatency,
                kAudioObjectPropertyScopeGlobal,
                &mut v,
            )
            .map(|_| v[0])
        })
        .unwrap_or(0);
    Some(Latency {
        frames: latency + stream,
        rate: rate[0],
        safety,
        buffer,
    })
}

/// Elsewhere there is no HAL: cpal's `playback` is used.
#[cfg(not(target_os = "macos"))]
pub fn output_latency(_on: &On) -> Option<Latency> {
    None
}

#[cfg(test)]
mod tests {
    use super::On;

    /// An output that is not there has no latency: never the default's in
    /// its place.
    #[test]
    fn an_output_that_is_not_there_has_no_latency() {
        for id in ["coreaudio:ddi-test-no-such-output", "alsa:hw:9", "", "odd"] {
            assert_eq!(super::output_latency(&On::Chosen(id.into())), None, "{id}");
        }
    }

    #[test]
    fn reads_the_default_device_where_there_is_one() {
        // Machines without an output device (CI) read nothing.
        if let Some(l) = super::output_latency(&On::Default) {
            assert!(l.rate >= 8_000.0 && l.rate <= 384_000.0, "{l:?}");
            assert!(l.frames < 48_000, "{l:?}");
            assert!(l.nanos() >= 0);
        }
    }
}
