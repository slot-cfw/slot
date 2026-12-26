use slot_android::lifecycle::{step_for, Step};

#[test]
fn android_lifecycle_events_save_detach_and_quit() {
    {
        assert_eq!(step_for("Stop"), Step::Save);
    }
    {
        assert_eq!(step_for("Pause"), Step::Pause);
        assert_eq!(step_for("Resume"), Step::Resume);
    }
    {
        assert_eq!(step_for("TerminateWindow"), Step::Detach);
        assert_eq!(step_for("InitWindow"), Step::Attach);
    }
    {
        assert_eq!(step_for("Destroy"), Step::Quit);
    }
}
