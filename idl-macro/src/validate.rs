//! Validates IDL document names, shapes, discriminators, and referenced types.

use crate::{
    schema::{IdlDocument, IdlField, IdlTypeDef},
    type_parser::{IdlType, MAX_TYPE_DEPTH, is_signed_integer_name, parse_type},
};
use std::collections::{HashMap, HashSet};

mod resources;

use resources::validate_resources;

/// Validates the complete IDL document before any Rust code is generated.
pub(crate) fn validate_document(document: &IdlDocument) -> Result<(), String> {
    let _app_id = document.metadata.app_id;
    validate_ident("metadata.name", &document.metadata.name)?;

    let type_names = collect_type_names(&document.types)?;
    validate_instructions(document, &type_names)?;
    validate_type_defs(&document.types, &type_names)?;
    validate_resources(&document.resources, &type_names)?;
    validate_events(document, &type_names)
}

struct TypeNames<'a> {
    custom: HashSet<&'a str>,
    builtin: HashSet<&'a str>,
}

impl TypeNames<'_> {
    fn contains(&self, name: &str) -> bool {
        self.custom.contains(name) || self.builtin.contains(name)
    }
}

fn collect_type_names(types: &[IdlTypeDef]) -> Result<TypeNames<'_>, String> {
    let mut names = HashMap::with_capacity(types.len());
    let mut custom = HashSet::new();
    let mut builtin = HashSet::new();
    for (index, type_def) in types.iter().enumerate() {
        let path = format!("types.{index}.name");
        if let Some(first_path) = names.insert(type_def.name.as_str(), path.clone()) {
            return Err(format!(
                "duplicate IDL type `{}` at {path}; first seen at {first_path}",
                type_def.name
            ));
        }
        match type_def.kind.as_str() {
            "builtin" => {
                builtin.insert(type_def.name.as_str());
            },
            _ => {
                validate_ident(&path, &type_def.name)?;
                if is_reserved_type_name(&type_def.name) {
                    return Err(format!(
                        "reserved IDL type name `{}` at {path}",
                        type_def.name
                    ));
                }
                custom.insert(type_def.name.as_str());
            },
        }
    }
    let type_names = TypeNames { custom, builtin };
    for (index, type_def) in types.iter().enumerate() {
        if type_def.kind == "builtin" {
            validate_builtin_type_name(
                &format!("types.{index}.name"),
                &type_def.name,
                &type_names,
            )?;
        }
    }
    Ok(type_names)
}

fn is_reserved_type_name(name: &str) -> bool {
    matches!(
        name,
        "unit"
            | "Unit"
            | "bool"
            | "Bool"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "String"
            | "Address"
            | "Signer"
            | "AnySigner"
            | "PublicKey"
            | "Signature"
            | "Bitmap64"
            | "bytes"
            | "B96"
            | "B144"
            | "B256"
            | "PoolId"
            | "ValidatorId"
            | "Amount"
            | "Epoch"
            | "HashValue"
            | "ValidatorIndex"
            | "vec"
            | "array"
            | "tuple"
            | "option"
            | "map"
    ) || is_signed_integer_name(name)
}

fn validate_builtin_type_name(
    path: &str,
    name: &str,
    type_names: &TypeNames<'_>,
) -> Result<(), String> {
    if is_reserved_type_name(name) {
        return Ok(());
    }

    let parsed = parse_type(name, path)?;
    if !matches!(
        &parsed,
        IdlType::Vec(_)
            | IdlType::Array(_, _)
            | IdlType::Tuple(_)
            | IdlType::Option(_)
            | IdlType::Map(_, _)
    ) {
        return Err(format!("unknown builtin IDL type `{name}` at {path}"));
    }
    validate_defined_types(&parsed, path, type_names, 0)
}

fn validate_instructions(document: &IdlDocument, type_names: &TypeNames<'_>) -> Result<(), String> {
    let mut names = HashMap::with_capacity(document.instructions.len());
    let mut discriminators = HashMap::with_capacity(document.instructions.len());
    for (index, instruction) in document.instructions.iter().enumerate() {
        let instruction_path = format!("instructions.{index}");
        let name_path = format!("{instruction_path}.name");
        validate_ident(&name_path, &instruction.name)?;
        if let Some(first_path) = names.insert(instruction.name.as_str(), name_path.clone()) {
            return Err(format!(
                "duplicate instruction name `{}` at {name_path}; first seen at {first_path}",
                instruction.name
            ));
        }
        validate_ident(&format!("{instruction_path}.handler"), &instruction.handler)?;
        validate_instruction_kind(index, &instruction.kind)?;
        if instruction.sponsor && !matches!(instruction.kind.as_str(), "entry" | "write") {
            return Err(format!(
                "`sponsor` is only valid on entry instructions at {instruction_path}"
            ));
        }

        let discriminator_path = format!("{instruction_path}.discriminator");
        if u16::try_from(instruction.discriminator).is_err() {
            return Err(format!(
                "instruction discriminator `{}` exceeds u16 at {discriminator_path}",
                instruction.discriminator
            ));
        }
        if let Some(first_path) =
            discriminators.insert(instruction.discriminator, discriminator_path.clone())
        {
            return Err(format!(
                "duplicate instruction discriminator `{}` at {discriminator_path}; first seen at {first_path}",
                instruction.discriminator
            ));
        }

        validate_args(index, &instruction.args, type_names)?;
        if let Some(returns) = &instruction.returns {
            validate_type(
                &returns.ty,
                &format!("{instruction_path}.returns.type"),
                type_names,
            )?;
        }
    }

    Ok(())
}

fn validate_args(
    instruction_index: usize,
    args: &[crate::schema::IdlArg],
    type_names: &TypeNames<'_>,
) -> Result<(), String> {
    let mut names = HashMap::with_capacity(args.len());
    for (arg_index, arg) in args.iter().enumerate() {
        let arg_path = format!("instructions.{instruction_index}.args.{arg_index}");
        let name_path = format!("{arg_path}.name");
        validate_ident(&name_path, &arg.name)?;
        if let Some(first_path) = names.insert(arg.name.as_str(), name_path.clone()) {
            return Err(format!(
                "duplicate instruction arg name `{}` at {name_path}; first seen at {first_path}",
                arg.name
            ));
        }
        validate_type(&arg.ty, &format!("{arg_path}.type"), type_names)?;
    }
    Ok(())
}

fn validate_instruction_kind(index: usize, kind: &str) -> Result<(), String> {
    if matches!(kind, "entry" | "write" | "view") {
        return Ok(());
    }
    Err(format!(
        "invalid instruction kind `{kind}` at instructions.{index}.kind; expected `entry` or `view`"
    ))
}

fn validate_type_defs(types: &[IdlTypeDef], type_names: &TypeNames<'_>) -> Result<(), String> {
    for (index, type_def) in types.iter().enumerate() {
        let type_path = format!("types.{index}");
        match type_def.kind.as_str() {
            "builtin" => {
                ensure_empty(
                    &type_def.fields,
                    &format!("{type_path}.fields"),
                    "builtin type",
                )?;
                ensure_empty(
                    &type_def.variants,
                    &format!("{type_path}.variants"),
                    "builtin type",
                )?;
            },
            "struct" => {
                ensure_empty(
                    &type_def.variants,
                    &format!("{type_path}.variants"),
                    "struct type",
                )?;
                validate_fields(
                    &type_def.fields,
                    &format!("{type_path}.fields"),
                    type_names,
                    FieldNameMode::Named,
                )?;
            },
            "enum" => {
                ensure_empty(
                    &type_def.fields,
                    &format!("{type_path}.fields"),
                    "enum type",
                )?;
                validate_enum(type_def, &type_path, type_names)?;
            },
            kind => {
                return Err(format!(
                    "invalid IDL type kind `{kind}` at {type_path}.kind; expected `struct`, `enum`, or `builtin`"
                ));
            },
        }
    }
    Ok(())
}

fn validate_events(document: &IdlDocument, type_names: &TypeNames<'_>) -> Result<(), String> {
    let mut names = HashMap::with_capacity(document.events.len());
    for (index, event) in document.events.iter().enumerate() {
        let event_path = format!("events.{index}");
        let name_path = format!("{event_path}.name");
        validate_ident(&name_path, &event.name)?;
        if type_names.custom.contains(event.name.as_str()) {
            return Err(format!(
                "event name `{}` at {name_path} conflicts with an IDL type",
                event.name
            ));
        }
        if let Some(first_path) = names.insert(event.name.as_str(), name_path.clone()) {
            return Err(format!(
                "duplicate event name `{}` at {name_path}; first seen at {first_path}",
                event.name
            ));
        }
        validate_fields(
            &event.fields,
            &format!("{event_path}.fields"),
            type_names,
            FieldNameMode::Named,
        )?;
    }
    Ok(())
}

fn ensure_empty<T>(items: &[T], path: &str, owner: &str) -> Result<(), String> {
    if items.is_empty() {
        Ok(())
    } else {
        Err(format!("{owner} must not define entries at {path}"))
    }
}

fn validate_enum(
    type_def: &IdlTypeDef,
    type_path: &str,
    type_names: &TypeNames<'_>,
) -> Result<(), String> {
    let mut variant_names = HashMap::with_capacity(type_def.variants.len());
    for (index, variant) in type_def.variants.iter().enumerate() {
        let variant_path = format!("{type_path}.variants.{index}");
        let name_path = format!("{variant_path}.name");
        validate_ident(&name_path, &variant.name)?;
        if let Some(first_path) = variant_names.insert(variant.name.as_str(), name_path.clone()) {
            return Err(format!(
                "duplicate enum variant `{}` at {name_path}; first seen at {first_path}",
                variant.name
            ));
        }
        match variant.kind.as_str() {
            "unit" => ensure_empty(
                &variant.fields,
                &format!("{variant_path}.fields"),
                "unit variant",
            )?,
            "struct" => validate_fields(
                &variant.fields,
                &format!("{variant_path}.fields"),
                type_names,
                FieldNameMode::Named,
            )?,
            "tuple" => validate_fields(
                &variant.fields,
                &format!("{variant_path}.fields"),
                type_names,
                FieldNameMode::Tuple,
            )?,
            kind => {
                return Err(format!(
                    "invalid enum variant kind `{kind}` at {variant_path}.kind; expected `unit`, `struct`, or `tuple`"
                ));
            },
        }
    }
    Ok(())
}

fn validate_fields(
    fields: &[IdlField],
    path_prefix: &str,
    type_names: &TypeNames<'_>,
    name_mode: FieldNameMode,
) -> Result<(), String> {
    let mut names = HashMap::with_capacity(fields.len());
    for (index, field) in fields.iter().enumerate() {
        let field_path = format!("{path_prefix}.{index}");
        match (&field.name, name_mode) {
            (Some(name), FieldNameMode::Named) => {
                let name_path = format!("{field_path}.name");
                validate_ident(&name_path, name)?;
                if let Some(first_path) = names.insert(name.as_str(), name_path.clone()) {
                    return Err(format!(
                        "duplicate struct field name `{name}` at {name_path}; first seen at {first_path}"
                    ));
                }
            },
            (None, FieldNameMode::Named) => {
                return Err(format!("missing struct field name at {field_path}.name"));
            },
            (Some(name), FieldNameMode::Tuple) => {
                validate_tuple_field_name(path_prefix, index, name)?
            },
            (None, FieldNameMode::Tuple) => {},
        }
        validate_type(&field.ty, &format!("{field_path}.type"), type_names)?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum FieldNameMode {
    Named,
    Tuple,
}

fn validate_tuple_field_name(path_prefix: &str, index: usize, name: &str) -> Result<(), String> {
    if name == index.to_string() {
        return Ok(());
    }
    Err(format!(
        "invalid tuple field name `{name}` at {path_prefix}.{index}.name; expected `{index}`"
    ))
}

fn validate_type(source: &str, path: &str, type_names: &TypeNames<'_>) -> Result<(), String> {
    let parsed = parse_type(source, path)?;
    validate_defined_types(&parsed, path, type_names, 0)
}

fn validate_defined_types(
    ty: &IdlType,
    path: &str,
    type_names: &TypeNames<'_>,
    depth: usize,
) -> Result<(), String> {
    if depth > MAX_TYPE_DEPTH {
        return Err(format!(
            "IDL type validation exceeds maximum depth {MAX_TYPE_DEPTH} at {path}"
        ));
    }
    let next_depth = depth + 1;
    match ty {
        IdlType::Vec(inner) | IdlType::Array(inner, _) | IdlType::Option(inner) => {
            validate_defined_types(inner, path, type_names, next_depth)
        },
        IdlType::Tuple(items) => {
            for item in items {
                validate_defined_types(item, path, type_names, next_depth)?;
            }
            Ok(())
        },
        IdlType::Map(key, value) => {
            validate_defined_types(key, path, type_names, next_depth)?;
            validate_defined_types(value, path, type_names, next_depth)
        },
        IdlType::Defined(name) if !type_names.contains(name.as_str()) => {
            Err(format!("unknown IDL type `{name}` at {path}"))
        },
        _ => Ok(()),
    }
}

fn validate_ident(path: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("empty identifier at {path}"));
    }
    syn::parse_str::<syn::Ident>(value)
        .map(|_| ())
        .map_err(|_| format!("invalid identifier `{value}` at {path}"))
}
