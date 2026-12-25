use std::collections::HashMap;
use std::time::Instant;

use gpui::{
    Div, InteractiveElement, Pixels, ScrollDelta, ScrollHandle, ScrollWheelEvent, Styled,
    WeakEntity, div, point, px,
};

use super::RootView;

/// Identifies each tracked vertical scroll surface managed by [`SmoothScrollController`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SmoothScrollId {
    Meeting,
    Page,
    Sidebar,
    Transcript,
    SpeakerMergeList,
    SettingsDictList,
    SpeakerClipsList,
    SpeakerPickerMenu,
    AudioSettingsPopover,
    RecordingSettingsModal,
    DiarizeSpeakersList,
}

/// Exponential decay rate (1/s) tuned so a discrete mouse wheel notch (48–120 px)
/// glides to rest within 120–180 ms across 60 Hz, 120 Hz, and 240 Hz displays.
const DECAY_RATE: f32 = 32.0;

/// Clamp per-frame delta time so frame hiccups or window pauses never cause large jumps.
const MIN_DT_SECS: f32 = 0.001;
const MAX_DT_SECS: f32 = 0.050;

/// Snap to target and stop scheduling frames once remaining distance drops below 0.5 px.
const SNAP_EPSILON_PX: f32 = 0.5;

/// Threshold above which a discrepancy between the handle's current Y offset and our
/// last applied Y offset is treated as an external scroll mutation.
const EXTERNAL_DRIFT_EPSILON_PX: f32 = 0.5;

#[cfg(test)]
#[derive(Debug)]
struct MockScrollState {
    offset_y: f32,
    max_offset_y: f32,
}

#[derive(Clone)]
enum ScrollTarget {
    Handle(ScrollHandle),
    #[cfg(test)]
    Mock(std::rc::Rc<std::cell::RefCell<MockScrollState>>),
}

impl ScrollTarget {
    fn offset_xy(&self) -> (Pixels, f32) {
        match self {
            ScrollTarget::Handle(h) => {
                let off = h.offset();
                (off.x, off.y.as_f32())
            }
            #[cfg(test)]
            ScrollTarget::Mock(m) => (px(0.0), m.borrow().offset_y),
        }
    }

    fn max_offset_y(&self) -> f32 {
        match self {
            ScrollTarget::Handle(h) => h.max_offset().y.as_f32().max(0.0),
            #[cfg(test)]
            ScrollTarget::Mock(m) => m.borrow().max_offset_y.max(0.0),
        }
    }

    fn set_offset_y(&self, x: Pixels, y: f32) {
        match self {
            ScrollTarget::Handle(h) => h.set_offset(point(x, px(y))),
            #[cfg(test)]
            ScrollTarget::Mock(m) => {
                m.borrow_mut().offset_y = y;
            }
        }
    }
}

struct SmoothScrollTrack {
    target: ScrollTarget,
    target_y: f32,
    last_applied_y: f32,
}

/// Result of advancing all active smooth scroll tracks by one display frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SmoothScrollStepResult {
    /// True if any tracked scroll handle's offset changed this frame.
    pub any_changed: bool,
    /// True if `#meeting-scroll` moved this frame (requiring sticky timestamp sync).
    pub meeting_changed: bool,
    /// True if at least one track remains active and another frame should be scheduled.
    pub keep_animating: bool,
}

/// Shared smooth-scroll animation controller owned by [`RootView`].
///
/// Tracks per-surface discrete mouse-wheel impulses and drives all active tracks
/// through a single frame-rate-independent `Window::on_next_frame` loop with zero
/// idle redraws once all tracks settle.
pub struct SmoothScrollController {
    tracks: HashMap<SmoothScrollId, SmoothScrollTrack>,
    frame_scheduled: bool,
    last_frame: Option<Instant>,
}

impl Default for SmoothScrollController {
    fn default() -> Self {
        Self::new()
    }
}

impl SmoothScrollController {
    pub fn new() -> Self {
        Self {
            tracks: HashMap::new(),
            frame_scheduled: false,
            last_frame: None,
        }
    }

    /// Feeds a discrete vertical pixel delta (converted from `ScrollDelta::Lines`) into the
    /// controller. Returns `true` if the caller should schedule the single frame loop via
    /// `Window::on_next_frame`.
    pub fn enqueue_lines(
        &mut self,
        id: SmoothScrollId,
        handle: ScrollHandle,
        delta_y: f32,
        now: Instant,
    ) -> bool {
        self.enqueue_target(id, ScrollTarget::Handle(handle), delta_y, now)
    }

    /// Applies a discrete vertical pixel delta immediately in a single step without
    /// scheduling `Window::on_next_frame` (used when reduced motion is active).
    pub fn apply_lines_immediate(
        &mut self,
        id: SmoothScrollId,
        handle: ScrollHandle,
        delta_y: f32,
    ) -> SmoothScrollStepResult {
        self.apply_target_immediate(id, ScrollTarget::Handle(handle), delta_y)
    }

    fn apply_target_immediate(
        &mut self,
        id: SmoothScrollId,
        target: ScrollTarget,
        delta_y: f32,
    ) -> SmoothScrollStepResult {
        self.tracks.remove(&id);
        if self.tracks.is_empty() {
            self.frame_scheduled = false;
            self.last_frame = None;
        }
        if delta_y.abs() < 0.001 {
            return SmoothScrollStepResult::default();
        }
        let max_y = target.max_offset_y();
        if max_y <= 0.5 {
            return SmoothScrollStepResult::default();
        }
        let (cur_x, cur_y) = target.offset_xy();
        let new_y = (cur_y + delta_y).clamp(-max_y, 0.0);
        if (new_y - cur_y).abs() <= 0.001 {
            return SmoothScrollStepResult::default();
        }
        target.set_offset_y(cur_x, new_y);
        SmoothScrollStepResult {
            any_changed: true,
            meeting_changed: id == SmoothScrollId::Meeting,
            keep_animating: false,
        }
    }

    fn enqueue_target(
        &mut self,
        id: SmoothScrollId,
        target: ScrollTarget,
        delta_y: f32,
        now: Instant,
    ) -> bool {
        if delta_y.abs() < 0.001 {
            return false;
        }
        let max_y = target.max_offset_y();
        if max_y <= 0.5 {
            self.tracks.remove(&id);
            return false;
        }
        let (_, cur_y) = target.offset_xy();

        let base_y = match self.tracks.get(&id) {
            Some(existing)
                if (cur_y - existing.last_applied_y).abs() <= EXTERNAL_DRIFT_EPSILON_PX =>
            {
                let remaining = existing.target_y - cur_y;
                if remaining * delta_y < 0.0 {
                    // Direction reversed: discard residual momentum immediately.
                    cur_y
                } else {
                    // Same direction: accumulate onto remaining target offset.
                    existing.target_y
                }
            }
            _ => cur_y,
        };

        let new_target_y = (base_y + delta_y).clamp(-max_y, 0.0);
        if (new_target_y - cur_y).abs() <= SNAP_EPSILON_PX {
            self.tracks.remove(&id);
            return false;
        }

        self.tracks.insert(
            id,
            SmoothScrollTrack {
                target,
                target_y: new_target_y,
                last_applied_y: cur_y,
            },
        );

        if !self.frame_scheduled {
            self.frame_scheduled = true;
            self.last_frame = Some(now);
            true
        } else {
            false
        }
    }

    /// Advances all active tracks by one frame using clamped elapsed time since the previous frame.
    pub fn step(&mut self, now: Instant) -> SmoothScrollStepResult {
        let dt = self
            .last_frame
            .map(|prev| now.saturating_duration_since(prev).as_secs_f32())
            .unwrap_or(1.0 / 60.0)
            .clamp(MIN_DT_SECS, MAX_DT_SECS);
        self.last_frame = Some(now);

        let alpha = 1.0 - (-DECAY_RATE * dt).exp();
        let mut any_changed = false;
        let mut meeting_changed = false;
        let mut finished: Vec<SmoothScrollId> = Vec::new();

        for (&id, track) in self.tracks.iter_mut() {
            let (cur_x, cur_y) = track.target.offset_xy();
            let max_y = track.target.max_offset_y();

            // Cancel cleanly if an external action mutated the scroll offset.
            if (cur_y - track.last_applied_y).abs() > EXTERNAL_DRIFT_EPSILON_PX {
                finished.push(id);
                continue;
            }

            track.target_y = track.target_y.clamp(-max_y, 0.0);
            let remaining = track.target_y - cur_y;

            if remaining.abs() <= SNAP_EPSILON_PX {
                if remaining.abs() > 0.001 {
                    track.target.set_offset_y(cur_x, track.target_y);
                    any_changed = true;
                    if id == SmoothScrollId::Meeting {
                        meeting_changed = true;
                    }
                }
                finished.push(id);
                continue;
            }

            let next_y = (cur_y + remaining * alpha).clamp(-max_y, 0.0);
            let after_remaining = track.target_y - next_y;

            if after_remaining.abs() <= SNAP_EPSILON_PX {
                track.target.set_offset_y(cur_x, track.target_y);
                track.last_applied_y = track.target_y;
                any_changed = true;
                if id == SmoothScrollId::Meeting {
                    meeting_changed = true;
                }
                finished.push(id);
            } else {
                track.target.set_offset_y(cur_x, next_y);
                track.last_applied_y = next_y;
                any_changed = true;
                if id == SmoothScrollId::Meeting {
                    meeting_changed = true;
                }
            }
        }

        for id in finished {
            self.tracks.remove(&id);
        }

        let keep_animating = !self.tracks.is_empty();
        if !keep_animating {
            self.frame_scheduled = false;
            self.last_frame = None;
        }

        SmoothScrollStepResult {
            any_changed,
            meeting_changed,
            keep_animating,
        }
    }

    /// Cancels any in-flight smooth animation for a specific scroll container.
    pub fn cancel(&mut self, id: SmoothScrollId) {
        self.tracks.remove(&id);
    }

    /// Cancels all in-flight smooth scroll animations.
    pub fn cancel_all(&mut self) {
        self.tracks.clear();
    }

    /// Returns `true` if any smooth scroll track is currently active.
    #[cfg(test)]
    pub fn has_active_tracks(&self) -> bool {
        !self.tracks.is_empty()
    }

    /// Returns `true` if a specific scroll surface currently has an active track.
    #[cfg(test)]
    pub fn is_animating(&self, id: SmoothScrollId) -> bool {
        self.tracks.contains_key(&id)
    }

    /// Returns `true` if a `Window::on_next_frame` callback is currently scheduled.
    #[cfg(test)]
    pub fn is_frame_scheduled(&self) -> bool {
        self.frame_scheduled
    }

    #[cfg(test)]
    pub fn enqueue_mock_for_test(&mut self, id: SmoothScrollId, max_offset_y: f32, delta_y: f32) -> bool {
        let state = std::rc::Rc::new(std::cell::RefCell::new(MockScrollState {
            offset_y: 0.0,
            max_offset_y,
        }));
        self.enqueue_target(id, ScrollTarget::Mock(state), delta_y, Instant::now())
    }
}

/// Builds a full-size inner child wrapper (`w_full().min_h_full()`) that intercepts discrete
/// `ScrollDelta::Lines` wheel events before the parent `overflow_y_scroll()` container's native
/// GPUI scroll listener runs, while letting `ScrollDelta::Pixels` (precision touchpad) events
/// pass through untouched 1:1.
///
/// Outer container padding should be placed on this wrapper so wheel events over horizontal
/// or vertical margins still hit the wrapper.
pub fn smooth_scroll_wrapper(
    id: SmoothScrollId,
    handle: ScrollHandle,
    root: WeakEntity<RootView>,
) -> Div {
    div()
        .w_full()
        .min_h_full()
        .on_scroll_wheel(move |ev: &ScrollWheelEvent, window, cx| match ev.delta {
            ScrollDelta::Lines(_) => {
                let delta_y = ev.delta.pixel_delta(window.line_height()).y.as_f32();
                let _ = root.update(cx, |r, cx| {
                    r.handle_smooth_scroll_lines(id, handle.clone(), delta_y, window, cx);
                });
                cx.stop_propagation();
            }
            ScrollDelta::Pixels(_) => {
                let _ = root.update(cx, |r, _| {
                    r.cancel_smooth_scroll(id);
                });
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    fn mock_target(offset_y: f32, max_offset_y: f32) -> (ScrollTarget, Rc<RefCell<MockScrollState>>) {
        let state = Rc::new(RefCell::new(MockScrollState {
            offset_y,
            max_offset_y,
        }));
        (ScrollTarget::Mock(state.clone()), state)
    }

    #[test]
    fn single_impulse_settles_within_120_to_180ms_across_refresh_rates() {
        for hz in [60_u64, 120, 240] {
            let mut ctrl = SmoothScrollController::new();
            let (target, state) = mock_target(0.0, 2000.0);
            let t0 = Instant::now();
            let step_dur = Duration::from_secs_f64(1.0 / hz as f64);

            // Standard discrete mouse wheel tick: 3 lines * 20px = -60px downward.
            assert!(ctrl.enqueue_target(SmoothScrollId::Meeting, target, -60.0, t0));
            assert!(ctrl.is_frame_scheduled());

            let mut now = t0 + step_dur;
            let first = ctrl.step(now);
            assert!(first.any_changed, "must move on first frame at {hz}Hz");
            assert!(first.meeting_changed);
            let first_y = state.borrow().offset_y;
            assert!(
                first_y < -5.0 && first_y > -60.0,
                "first frame should move smoothly without jumping at {hz}Hz: got {first_y}"
            );

            let mut frames = 1_u32;
            let mut res = first;
            while res.keep_animating {
                now += step_dur;
                res = ctrl.step(now);
                frames += 1;
                assert!(frames < 200, "animation failed to settle at {hz}Hz");
            }

            let elapsed_ms = now.duration_since(t0).as_secs_f32() * 1000.0;
            assert!(
                (120.0..=180.0).contains(&elapsed_ms),
                "expected 120..=180ms settling at {hz}Hz, got {elapsed_ms:.1}ms ({frames} frames)"
            );
            assert!((state.borrow().offset_y - (-60.0)).abs() < 0.01);
            assert!(!ctrl.has_active_tracks());
            assert!(!ctrl.is_frame_scheduled());
        }
    }

    #[test]
    fn rapid_same_direction_ticks_accumulate_without_double_scheduling() {
        let mut ctrl = SmoothScrollController::new();
        let (target, state) = mock_target(0.0, 2000.0);
        let t0 = Instant::now();

        assert!(ctrl.enqueue_target(SmoothScrollId::Page, target.clone(), -60.0, t0));
        // Second and third rapid ticks must reuse the single scheduled frame loop.
        assert!(!ctrl.enqueue_target(
            SmoothScrollId::Page,
            target.clone(),
            -60.0,
            t0 + Duration::from_millis(8)
        ));
        assert!(!ctrl.enqueue_target(
            SmoothScrollId::Page,
            target,
            -60.0,
            t0 + Duration::from_millis(16)
        ));

        let mut now = t0;
        for _ in 0..40 {
            now += Duration::from_millis(16);
            let res = ctrl.step(now);
            if !res.keep_animating {
                break;
            }
        }

        assert!((state.borrow().offset_y - (-180.0)).abs() < 0.01);
        assert!(!ctrl.is_frame_scheduled());
    }

    #[test]
    fn reversing_direction_cancels_residual_momentum_immediately() {
        let mut ctrl = SmoothScrollController::new();
        let (target, state) = mock_target(-200.0, 2000.0);
        let t0 = Instant::now();

        assert!(ctrl.enqueue_target(SmoothScrollId::Sidebar, target.clone(), -120.0, t0));
        let t1 = t0 + Duration::from_millis(16);
        ctrl.step(t1);
        let mid_y = state.borrow().offset_y;
        assert!(mid_y < -200.0 && mid_y > -320.0);

        // Reverse direction upward by +60px: target must be mid_y + 60, not -320 + 60.
        assert!(!ctrl.enqueue_target(SmoothScrollId::Sidebar, target, 60.0, t1));

        let mut now = t1;
        for _ in 0..40 {
            now += Duration::from_millis(16);
            if !ctrl.step(now).keep_animating {
                break;
            }
        }

        assert!(
            (state.borrow().offset_y - (mid_y + 60.0)).abs() < 0.01,
            "expected {}, got {}",
            mid_y + 60.0,
            state.borrow().offset_y
        );
    }

    #[test]
    fn target_clamps_to_scroll_bounds_and_ignores_boundary_noop() {
        let mut ctrl = SmoothScrollController::new();
        let (target, state) = mock_target(0.0, 100.0);
        let t0 = Instant::now();

        // Already at top (0.0); scrolling upward should not schedule a frame.
        assert!(!ctrl.enqueue_target(SmoothScrollId::Transcript, target.clone(), 60.0, t0));
        assert!(!ctrl.is_frame_scheduled());

        // Scrolling down past max_offset (100.0) clamps to -100.0.
        assert!(ctrl.enqueue_target(SmoothScrollId::Transcript, target, -300.0, t0));
        let mut now = t0;
        for _ in 0..40 {
            now += Duration::from_millis(16);
            if !ctrl.step(now).keep_animating {
                break;
            }
        }
        assert!((state.borrow().offset_y - (-100.0)).abs() < 0.01);
        assert!(!ctrl.is_frame_scheduled());
    }

    #[test]
    fn dt_clamp_prevents_large_jump_after_frame_stall() {
        let mut ctrl = SmoothScrollController::new();
        let (target, state) = mock_target(0.0, 2000.0);
        let t0 = Instant::now();

        assert!(ctrl.enqueue_target(SmoothScrollId::Meeting, target, -200.0, t0));
        // Simulate a 500ms stall; dt must be clamped to 50ms.
        let res = ctrl.step(t0 + Duration::from_millis(500));
        assert!(res.keep_animating);
        let expected_alpha = 1.0 - (-DECAY_RATE * MAX_DT_SECS).exp();
        let expected_y = -200.0 * expected_alpha;
        assert!(
            (state.borrow().offset_y - expected_y).abs() < 0.1,
            "expected {expected_y}, got {}",
            state.borrow().offset_y
        );
    }

    #[test]
    fn external_offset_mutation_cancels_track_cleanly() {
        let mut ctrl = SmoothScrollController::new();
        let (target, state) = mock_target(0.0, 2000.0);
        let t0 = Instant::now();

        assert!(ctrl.enqueue_target(SmoothScrollId::SpeakerMergeList, target, -150.0, t0));
        let t1 = t0 + Duration::from_millis(16);
        ctrl.step(t1);
        assert!(ctrl.is_animating(SmoothScrollId::SpeakerMergeList));

        // Simulate external scrollbar drag or programmatic set_offset.
        state.borrow_mut().offset_y = -900.0;

        let res = ctrl.step(t1 + Duration::from_millis(16));
        assert!(!res.any_changed);
        assert!(!res.keep_animating);
        assert!(!ctrl.is_animating(SmoothScrollId::SpeakerMergeList));
        assert!(!ctrl.is_frame_scheduled());
        assert!((state.borrow().offset_y - (-900.0)).abs() < 0.01);
    }

    #[test]
    fn immediate_lines_apply_in_one_step_without_scheduling_frame() {
        let mut ctrl = SmoothScrollController::new();
        let (target, state) = mock_target(0.0, 200.0);

        let res = ctrl.apply_target_immediate(SmoothScrollId::Meeting, target.clone(), -60.0);
        assert!(res.any_changed);
        assert!(res.meeting_changed);
        assert!(!res.keep_animating);
        assert!(!ctrl.has_active_tracks());
        assert!(!ctrl.is_frame_scheduled());
        assert!((state.borrow().offset_y - (-60.0)).abs() < 0.01);

        // Clamps to scroll bounds and ignores no-op deltas at boundary.
        let clamped = ctrl.apply_target_immediate(SmoothScrollId::Meeting, target.clone(), -500.0);
        assert!(clamped.any_changed);
        assert!(!clamped.keep_animating);
        assert!(!ctrl.is_frame_scheduled());
        assert!((state.borrow().offset_y - (-200.0)).abs() < 0.01);

        let noop = ctrl.apply_target_immediate(SmoothScrollId::Meeting, target, -60.0);
        assert!(!noop.any_changed);
        assert!(!ctrl.is_frame_scheduled());
    }
}
