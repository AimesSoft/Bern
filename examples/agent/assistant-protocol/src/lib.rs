#[bern::protocol(namespace = "assistant", version = 1)]
pub mod assistant {
    use bern::prelude::*;
    #[state]
    pub struct State {
        #[content]
        pub endpoint: String,
        #[content]
        pub model: String,
        pub has_key: bool,
        #[content]
        pub reply: String,
        pub busy: bool,
    }
    #[commands]
    pub trait Commands {
        fn save(
            &mut self,
            endpoint: String,
            model: String,
            key: String,
        ) -> Result<(), CommandError>;
        fn test(
            &mut self,
            endpoint: String,
            model: String,
            key: String,
        ) -> Result<(), CommandError>;
        fn clear_key(&mut self) -> Result<(), CommandError>;
        fn ask(&mut self, prompt: String) -> Result<(), CommandError>;
        fn cancel(&mut self) -> Result<(), CommandError>;
    }
}
