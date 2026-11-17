//! Start at login. `SMAppService` needs the `.app` bundle, which Plan 4
//! builds; until then this says so.

use crate::LoginItem;

pub struct MacLoginStub;

impl LoginItem for MacLoginStub {
    fn apply(&mut self, _on: bool) -> Result<(), String> {
        Err("Start at login isn't available in this build yet.".into())
    }
}
