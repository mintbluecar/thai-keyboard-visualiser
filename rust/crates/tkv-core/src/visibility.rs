/// Whether the keyboard should be shown: driven by the input source, a
/// manual hide or show from the user, and a transient hide while Caps Lock
/// output is on screen instead of Thai.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visibility {
    is_thai: bool,
    /// The user hid the keyboard; lasts until the input source changes (even
    /// to another Thai source) or the user shows it again.
    user_hidden: bool,
    /// The user showed the keyboard; it then shows whatever the input source
    /// or Caps Lock. Lasts until the user hides it or the source changes.
    user_shown: bool,
}

impl Visibility {
    pub fn new(is_thai: bool) -> Self {
        Visibility { is_thai, user_hidden: false, user_shown: false }
    }

    /// Always clears a user hide or show, even between two Thai sources.
    pub fn input_source_changed(&mut self, is_thai: bool) {
        *self = Visibility::new(is_thai);
    }

    pub fn user_hide(&mut self) {
        self.user_hidden = true;
        self.user_shown = false;
    }

    pub fn user_show(&mut self) {
        self.user_hidden = false;
        self.user_shown = true;
    }

    /// `true` when the user chose Show, or the source is Thai, the user
    /// hasn't hidden it, and it isn't hidden to show what Caps Lock types.
    pub fn is_visible(&self, hidden_for_caps: bool) -> bool {
        self.user_shown || (self.is_thai && !self.user_hidden && !hidden_for_caps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_when_not_thai() {
        assert!(!Visibility::new(false).is_visible(false));
    }

    #[test]
    fn user_hide_lasts_until_source_changes() {
        let mut v = Visibility::new(true);
        v.user_hide();
        assert!(!v.is_visible(false));
        v.input_source_changed(false);
        v.input_source_changed(true);
        assert!(v.is_visible(false));
    }

    #[test]
    fn switching_between_two_thai_sources_also_clears_hide() {
        let mut v = Visibility::new(true);
        v.user_hide();
        v.input_source_changed(true);
        assert!(v.is_visible(false));
    }

    #[test]
    fn user_show_overrides_hide() {
        let mut v = Visibility::new(true);
        v.user_hide();
        v.user_show();
        assert!(v.is_visible(false));
    }

    #[test]
    fn caps_hides_but_user_hide_still_wins_after_caps_off() {
        let mut v = Visibility::new(true);
        assert!(!v.is_visible(true));
        v.user_hide();
        assert!(!v.is_visible(false));
    }

    #[test]
    fn new_launch_in_thai_is_visible() {
        assert!(Visibility::new(true).is_visible(false));
    }

    #[test]
    fn user_show_shows_even_when_not_thai() {
        let mut v = Visibility::new(false);
        v.user_show();
        assert!(v.is_visible(false));
    }

    #[test]
    fn user_show_overrides_caps_hide() {
        let mut v = Visibility::new(true);
        v.user_show();
        assert!(v.is_visible(true));
    }

    #[test]
    fn source_change_ends_user_show() {
        let mut v = Visibility::new(false);
        v.user_show();
        v.input_source_changed(false);
        assert!(!v.is_visible(false));
    }

    #[test]
    fn user_hide_ends_user_show() {
        let mut v = Visibility::new(false);
        v.user_show();
        v.user_hide();
        assert!(!v.is_visible(false));
    }
}
