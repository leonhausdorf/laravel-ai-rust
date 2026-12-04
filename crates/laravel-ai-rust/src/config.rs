use laravel::config::Section;

/// The settings that apply to every provider.
#[derive(Debug, Clone, Section)]
pub struct AiConfig {
    /// The provider agents run on unless they or the prompt name another.
    #[env("AI_DEFAULT_PROVIDER", default = "anthropic")]
    pub default_provider: String,
}
