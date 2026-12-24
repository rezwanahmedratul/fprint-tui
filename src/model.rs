#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hand {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Finger {
    Thumb,
    Index,
    Middle,
    Ring,
    Little,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FingerSlot {
    pub hand: Hand,
    pub finger: Finger,
}

impl FingerSlot {
    #[cfg(test)]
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

    pub const fn as_fprintd_name(self) -> &'static str {
        match (self.hand, self.finger) {
            (Hand::Left, Finger::Thumb) => "left-thumb",
            (Hand::Left, Finger::Index) => "left-index-finger",
            (Hand::Left, Finger::Middle) => "left-middle-finger",
            (Hand::Left, Finger::Ring) => "left-ring-finger",
            (Hand::Left, Finger::Little) => "left-little-finger",
            (Hand::Right, Finger::Thumb) => "right-thumb",
            (Hand::Right, Finger::Index) => "right-index-finger",
            (Hand::Right, Finger::Middle) => "right-middle-finger",
            (Hand::Right, Finger::Ring) => "right-ring-finger",
            (Hand::Right, Finger::Little) => "right-little-finger",
        }
    }

    pub fn from_fprintd_name(name: &str) -> Option<Self> {
        match name {
            "left-thumb" => Some(Self::new(Hand::Left, Finger::Thumb)),
            "left-index-finger" => Some(Self::new(Hand::Left, Finger::Index)),
            "left-middle-finger" => Some(Self::new(Hand::Left, Finger::Middle)),
            "left-ring-finger" => Some(Self::new(Hand::Left, Finger::Ring)),
            "left-little-finger" => Some(Self::new(Hand::Left, Finger::Little)),
            "right-thumb" => Some(Self::new(Hand::Right, Finger::Thumb)),
            "right-index-finger" => Some(Self::new(Hand::Right, Finger::Index)),
            "right-middle-finger" => Some(Self::new(Hand::Right, Finger::Middle)),
            "right-ring-finger" => Some(Self::new(Hand::Right, Finger::Ring)),
            "right-little-finger" => Some(Self::new(Hand::Right, Finger::Little)),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match (self.hand, self.finger) {
            (Hand::Left, Finger::Thumb) => "Left Thumb",
            (Hand::Left, Finger::Index) => "Left Index",
            (Hand::Left, Finger::Middle) => "Left Middle",
            (Hand::Left, Finger::Ring) => "Left Ring",
            (Hand::Left, Finger::Little) => "Left Little",
            (Hand::Right, Finger::Thumb) => "Right Thumb",
            (Hand::Right, Finger::Index) => "Right Index",
            (Hand::Right, Finger::Middle) => "Right Middle",
            (Hand::Right, Finger::Ring) => "Right Ring",
            (Hand::Right, Finger::Little) => "Right Little",
        }
    }

    pub const fn move_left(self) -> Self {
        Self::new(Hand::Left, self.finger)
    }

    pub const fn move_right(self) -> Self {
        Self::new(Hand::Right, self.finger)
    }

    pub const fn move_up(self) -> Self {
        let finger = match self.finger {
            Finger::Thumb => Finger::Thumb,
            Finger::Index => Finger::Thumb,
            Finger::Middle => Finger::Index,
            Finger::Ring => Finger::Middle,
            Finger::Little => Finger::Ring,
        };
        Self::new(self.hand, finger)
    }

    pub const fn move_down(self) -> Self {
        let finger = match self.finger {
            Finger::Thumb => Finger::Index,
            Finger::Index => Finger::Middle,
            Finger::Middle => Finger::Ring,
            Finger::Ring => Finger::Little,
            Finger::Little => Finger::Little,
        };
        Self::new(self.hand, finger)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanType {
    Press,
    Swipe,
}

impl ScanType {
    pub fn from_fprintd(s: &str) -> Self {
        match s {
            "swipe" => Self::Swipe,
            _ => Self::Press,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Press => "press",
            Self::Swipe => "swipe",
        }
    }

    pub const fn prompt(self) -> &'static str {
        match self {
            Self::Press => "Press finger firmly on the reader",
            Self::Swipe => "Swipe finger steadily across the reader",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReaderInfo {
    pub name: String,
    pub scan_type: ScanType,
    pub num_enroll_stages: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FingerPresence {
    pub needed: bool,
    pub present: bool,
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
