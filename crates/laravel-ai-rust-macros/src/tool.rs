use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::parse::Parser;
use syn::{Expr, FnArg, GenericArgument, ItemFn, Lit, LitStr, Meta, PathArguments, Type};

pub(crate) fn expand(arguments: TokenStream, item: TokenStream) -> syn::Result<TokenStream> {
    let function: ItemFn = syn::parse2(item)?;
    let mut name = None;

    syn::meta::parser(|meta| {
        if meta.path.is_ident("name") {
            name = Some(meta.value()?.parse::<LitStr>()?);
            Ok(())
        } else {
            Err(meta.error("a tool only takes `name = \"..\"`"))
        }
    })
    .parse2(arguments)?;

    if function.sig.asyncness.is_none() {
        return Err(syn::Error::new_spanned(
            function.sig.fn_token,
            "a tool is an `async fn`",
        ));
    }
    if !function.sig.generics.params.is_empty() {
        return Err(syn::Error::new_spanned(
            &function.sig.generics,
            "a tool can't be generic",
        ));
    }

    let description = description(&function)?;
    let ident = &function.sig.ident;
    let name = name.unwrap_or_else(|| LitStr::new(&ident.to_string(), ident.span()));
    let visibility = &function.vis;

    let parameters = function
        .sig
        .inputs
        .iter()
        .map(|argument| match argument {
            FnArg::Typed(typed) => Ok(typed.ty.as_ref()),
            FnArg::Receiver(receiver) => {
                Err(syn::Error::new_spanned(receiver, "a tool takes no `self`"))
            }
        })
        .collect::<syn::Result<Vec<_>>>()?;

    let (input, services) = match parameters.split_first() {
        Some((first, rest)) if injected(first).is_none() => (Some(*first), rest.to_vec()),
        _ => (None, parameters.clone()),
    };

    let mut bindings = Vec::new();
    let mut arguments = Vec::new();

    let schema = match input {
        Some(input) => {
            bindings.push(quote! {
                let input: #input = ::laravel_ai::tools::__arguments(arguments)?;
            });
            arguments.push(quote!(input));
            quote!(::laravel_ai::tools::input_schema::<#input>())
        }
        None => quote!(::laravel_ai::tools::empty_input_schema()),
    };

    for (position, service) in services.iter().enumerate() {
        let Some(inner) = injected(service) else {
            return Err(syn::Error::new_spanned(
                service,
                "a tool takes its input first, then services as `Inject<T>`",
            ));
        };
        let binding = format_ident!("service_{position}");
        bindings.push(quote! {
            let #binding = ::laravel_ai::tools::__inject::<#inner>().await?;
        });
        arguments.push(quote!(#binding));
    }

    let ignored_arguments = input.is_none().then(|| quote!(let _ = arguments;));

    // The function stays as it is. A module of the same name holds its tool, since modules and
    // functions don't share a namespace, so `tools![find_contact]` finds `find_contact::Tool`...
    Ok(quote! {
        #function

        #[doc(hidden)]
        #visibility mod #ident {
            #[allow(unused_imports)]
            use super::*;

            /// The tool that calls the function of the same name.
            #[derive(Debug, Clone, Copy, Default)]
            pub struct Tool;

            #[automatically_derived]
            impl ::laravel_ai::Tool for Tool {
                fn name(&self) -> &str {
                    #name
                }

                fn description(&self) -> &str {
                    #description
                }

                fn input_schema(&self) -> ::laravel_ai::__private::serde_json::Value {
                    #schema
                }

                fn invoke(
                    &self,
                    arguments: ::laravel_ai::__private::serde_json::Value,
                ) -> ::laravel_ai::__private::BoxFuture<'_, ::std::result::Result<::std::string::String, ::laravel_ai::ToolError>> {
                    ::std::boxed::Box::pin(async move {
                        #ignored_arguments
                        #(#bindings)*
                        ::laravel_ai::tools::__output(super::#ident(#(#arguments),*).await)
                    })
                }
            }
        }
    })
}

/// The `T` of an `Inject<T>` parameter.
fn injected(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else {
        return None;
    };
    let segment = path.path.segments.last()?;
    if segment.ident != "Inject" {
        return None;
    }
    let PathArguments::AngleBracketed(generics) = &segment.arguments else {
        return None;
    };
    match generics.args.first()? {
        GenericArgument::Type(inner) => Some(inner),
        _ => None,
    }
}

fn description(function: &ItemFn) -> syn::Result<String> {
    let lines: Vec<String> = function
        .attrs
        .iter()
        .filter(|attribute| attribute.path().is_ident("doc"))
        .filter_map(|attribute| match &attribute.meta {
            Meta::NameValue(pair) => match &pair.value {
                Expr::Lit(literal) => match &literal.lit {
                    Lit::Str(text) => Some(text.value().trim().to_owned()),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        })
        .collect();

    let description = lines.join("\n").trim().to_owned();
    if description.is_empty() {
        return Err(syn::Error::new_spanned(
            &function.sig.ident,
            "a tool needs a doc comment: it's the description the model reads",
        ));
    }

    Ok(description)
}
