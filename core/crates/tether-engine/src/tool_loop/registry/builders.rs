use std::sync::Arc;

use tether_workspace::PathGuard;

use super::{ExploreTools, FileTools, RegistryError, ToolHandler, ToolRegistry};

pub(crate) fn default_registry(guard: PathGuard) -> ToolRegistry {
    match ToolRegistry::new(vec![
        Arc::new(FileTools::new(guard)),
        Arc::new(ExploreTools::new()),
    ]) {
        Ok(registry) => registry,
        Err(RegistryError::DuplicateTool(_)) => unreachable!("default tool names are unique"),
    }
}

pub(crate) fn registry_with(
    guard: PathGuard,
    extra: Vec<Arc<dyn ToolHandler>>,
) -> Result<ToolRegistry, RegistryError> {
    let mut handlers: Vec<Arc<dyn ToolHandler>> = vec![Arc::new(FileTools::new(guard))];
    handlers.extend(extra);
    handlers.push(Arc::new(ExploreTools::new()));
    ToolRegistry::new(handlers)
}

pub(crate) fn read_only(guard: PathGuard) -> ToolRegistry {
    ToolRegistry::from_single(Arc::new(FileTools::read_only(guard)))
}
