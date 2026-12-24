#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hand {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Finger {
    Thumb,
    Index,
    Middle,
    Ring,
    Little,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FingerSlot {
    pub hand: Hand,
    pub finger: Finger,
}

impl FingerSlot {
    pub const ALL: [Self; 10] = [
        Self::new(Hand::Left, Finger::Thumb),
        Self::new(Hand::Left, Finger::Index),
        Self::new(Hand::Left, Finger::Middle),
        Self::new(Hand::Left, Finger::Ring),
        Self::new(Hand::Left, Finger::Little),
        Self::new(Hand::Right, Finger::Thumb),
        Self::new(Hand::Right, Finger::Index),
        Self::new(Hand::Right, Finger::Middle),
        Self::new(Hand::Right, Finger::Ring),
        Self::new(Hand::Right, Finger::Little),
    ];

    pub const fn new(hand: Hand, finger: Finger) -> Self {
        Self { hand, finger }
    }

    pub fn as_fprintd_name(self) -> &'static str {
        todo!()
    }

    pub fn from_fprintd_name(_name: &str) -> Option<Self> {
        todo!()
    }

    pub fn label(self) -> &'static str {
        todo!()
    }

    pub fn move_left(self) -> Self {
        todo!()
    }

    pub fn move_right(self) -> Self {
        todo!()
    }

    pub fn move_up(self) -> Self {
        todo!()
    }

    pub fn move_down(self) -> Self {
        todo!()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanType {
    Press,
    Swipe,
}

impl ScanType {
    pub fn from_fprintd(_s: &str) -> Self {
        todo!()
    }

    pub fn as_str(self) -> &'static str {
        todo!()
    }

    pub fn prompt(self) -> &'static str {
        todo!()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderInfo {
    pub name: String,
    pub scan_type: ScanType,
    pub num_enroll_stages: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_fprintd_names_round_trip() {
        let expected = [
            "left-thumb",
            "left-index-finger",
            "left-middle-finger",
            "left-ring-finger",
            "left-little-finger",
            "right-thumb",
            "right-index-finger",
            "right-middle-finger",
            "right-ring-finger",
            "right-little-finger",
        ];

        assert_eq!(FingerSlot::ALL.len(), expected.len());
        for (slot, name) in FingerSlot::ALL.iter().zip(expected.iter()) {
            assert_eq!(slot.as_fprintd_name(), *name);
            assert_eq!(FingerSlot::from_fprintd_name(name), Some(*slot));
        }
        assert_eq!(FingerSlot::from_fprintd_name("unknown-finger"), None);
    }

    #[test]
    fn labels_are_human_readable() {
        assert_eq!(
            FingerSlot::new(Hand::Left, Finger::Thumb).label(),
            "Left Thumb"
        );
        assert_eq!(
            FingerSlot::new(Hand::Right, Finger::Index).label(),
            "Right Index"
        );
        assert_eq!(
            FingerSlot::new(Hand::Right, Finger::Little).label(),
            "Right Little"
        );
    }

    #[test]
    fn navigation_moves_between_hands_and_clamps_vertically() {
        let left_thumb = FingerSlot::new(Hand::Left, Finger::Thumb);
        assert_eq!(left_thumb.move_up(), left_thumb);
        assert_eq!(left_thumb.move_left(), left_thumb);
        assert_eq!(
            left_thumb.move_right(),
            FingerSlot::new(Hand::Right, Finger::Thumb)
        );
        assert_eq!(
            left_thumb.move_right().move_left(),
            left_thumb
        );

        let left_little = FingerSlot::new(Hand::Left, Finger::Little);
        assert_eq!(left_little.move_down(), left_little);
        assert_eq!(
            left_thumb
                .move_down()
                .move_down()
                .move_down()
                .move_down(),
            left_little
        );
        assert_eq!(
            left_little
                .move_up()
                .move_up()
                .move_up()
                .move_up(),
            left_thumb
        );
    }

    #[test]
    fn scan_type_parses_and_prompts() {
        assert_eq!(ScanType::from_fprintd("press"), ScanType::Press);
        assert_eq!(ScanType::from_fprintd("swipe"), ScanType::Swipe);
        assert_eq!(ScanType::from_fprintd("other"), ScanType::Press);
        assert_eq!(ScanType::Press.as_str(), "press");
        assert_eq!(ScanType::Swipe.as_str(), "swipe");
        assert!(ScanType::Press.prompt().contains("Press"));
        assert!(ScanType::Swipe.prompt().contains("Swipe"));
    }
}
