//! Validates resource declarations and their payload type references.

use super::{TypeNames, validate_ident, validate_type};
use crate::schema::IdlResource;
use std::collections::HashMap;

pub(super) fn validate_resources(
    resources: &[IdlResource],
    type_names: &TypeNames<'_>,
) -> Result<(), String> {
    let mut names = HashMap::with_capacity(resources.len());
    let mut type_tags = HashMap::with_capacity(resources.len());
    for (index, resource) in resources.iter().enumerate() {
        let resource_path = format!("resources.{index}");
        let name_path = format!("{resource_path}.name");
        let generated_name = resource.name.strip_prefix('_').ok_or_else(|| {
            format!(
                "resource name `{}` at {name_path} must start with `_`",
                resource.name
            )
        })?;
        validate_ident(&name_path, generated_name)?;
        if let Some(first_path) = names.insert(generated_name, name_path.clone()) {
            return Err(format!(
                "duplicate generated resource name `{generated_name}` at {name_path}; first seen at {first_path}"
            ));
        }

        let type_path = format!("{resource_path}.type");
        validate_type(&resource.ty, &type_path, type_names)?;
        let wire_type = resource.wire_type();
        if wire_type != resource.ty {
            validate_type(
                &wire_type,
                &format!("{resource_path}.ttl.fields"),
                type_names,
            )?;
        }
        if let Some((first_type, first_path)) = type_tags.insert(
            resource.type_tag,
            (wire_type.clone(), resource_path.clone()),
        ) && first_type != wire_type
        {
            return Err(format!(
                "resource type tag `{}` at {resource_path}.typeTag maps to `{wire_type}`, but first mapped to `{first_type}` at {first_path}.typeTag",
                resource.type_tag
            ));
        }
    }
    Ok(())
}
