//! MCP tool for `SetSetupStockSource` (#320, #5772): choose whether a declared
//! setup (other than the first) starts from its own stock or from what the
//! preceding setup leaves behind.
//!
//! Provenance: our own tool surface over `commands::SetSetupStockSource`.

use serde_json::{json, Map, Value};

use super::setup_tools::{cmd_err, obj};
use super::tools::{req_str, Tool};
use crate::commands::SetSetupStockSource;
use crate::script::Env;
use crate::setup_stock::{self, StockSource};

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "set_setup_stock_source",
    description: "Pick whether a declared setup (not the first) starts from its own stock (\"own\") or from what the preceding setup leaves behind (\"from_previous\"). One undo step. Refused by name on the first setup, an uncarryable setup transition, or when already using that source.",
    schema: s_set_setup_stock_source,
    run: set_setup_stock_source,
}];

fn s_set_setup_stock_source() -> Value {
    obj(
        json!({
            "setup": { "type": "string", "description": "A declared setup (not the first setup)." },
            "source": { "type": "string", "enum": ["own", "from_previous"], "description": "\"own\" for the setup's own stock, or \"from_previous\" for what the preceding setup leaves behind." }
        }),
        &["setup", "source"],
    )
}

fn set_setup_stock_source(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "setup")?;
    let word = req_str(a, "source")?;
    let source = StockSource::from_word(word)
        .ok_or_else(|| format!("\"source\" must be \"own\" or \"from_previous\", got {word:?}"))?;
    let cmd = SetSetupStockSource::new(&env.world, name, source).map_err(cmd_err)?;
    env.history.execute(&env.world, cmd);
    Ok(json!({
        "setup": name,
        "stock_source": source.word(),
        "stock_source_description": setup_stock::describe(&env.world, name),
    }))
}
