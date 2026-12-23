// Adapted from CopilotKit/OpenBot 9d046e09, MIT. See docs/licenses/OpenBot-MIT.txt.
use serde::{Deserialize, Serialize};

/// How a person proves they may use a provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Login {
    /// Sign in to the plan they already pay for. The default wherever it exists.
    Plan,
    /// Paste a key. Offered beside the plan, never behind it.
    ApiKey,
    /// A base URL, a key and a model name. The developer row and the everything-else row at once.
    Endpoint,
    /// Browser authorization for the provider's model API, with renewable credentials.
    Oauth,
}

/// One row on the model screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    /// Shown on every row, mark or no mark. See `mark`.
    pub name: String,
    pub summary: String,
    /// The ways in, in the order the screen offers them. First is the default.
    pub logins: Vec<Login>,
    /// The vendored icon's file stem, or `None` where no maintained set has one.
    ///
    /// A row with `None` is drawn with its name and nothing else. Nothing is invented to fill the
    /// space: a monogram somebody made up reads as the vendor's own mark.
    pub mark: Option<String>,
    /// One sentence the screen must show when this provider is chosen, and the page it links to.
    pub caution: Option<Caution>,
}

/// Something true about a provider that a person finds out too late otherwise.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Caution {
    pub says: String,
    pub reads_more_at: String,
}

pub fn catalogue() -> Vec<Provider> {
    vec![
        Provider {
            id: "antigravity".into(),
            name: "Gemini plan".into(),
            summary: "Sign in with Google to use your eligible subscription via the isolated Antigravity CLI.".into(),
            logins: vec![Login::Plan],
            mark: None,
            caution: None,
        },
        Provider {
            id: "google".into(),
            name: "Gemini API".into(),
            summary: "Use a Google AI Studio key for the Gemini API.".into(),
            /*
             * An API key only. The sign-in ran everyone's calls on one shared Google Cloud
             * project's quota, which refused most of them, and Google's own SDK takes no sign-in on
             * the Gemini API. A sign-in saved before this is refused at Start, and the screen asks
             * for a key in its place.
             */
            logins: vec![Login::Endpoint],
            mark: None,
            caution: None,
        },
        Provider {
            id: "ollama".into(),
            name: "Local Ollama".into(),
            summary: "Use an installed model on this computer.".into(),
            logins: vec![Login::Endpoint],
            // Deliberately unmarked: it stands for every provider rather than one, so any single
            // vendor's logo here would be a lie about what the row does. The window draws a plain
            // cloud in its tile instead (EndpointMark.tsx), as the web app does for this source.
            mark: None,
            caution: None,
        },
        Provider {
            id: "openai".into(),
            name: "ChatGPT".into(),
            summary: "Connect an eligible plan.".into(),
            mark: None,
            logins: vec![Login::Plan],
            caution: None,
        },
    ]
}
