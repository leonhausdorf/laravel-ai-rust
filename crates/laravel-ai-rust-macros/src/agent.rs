use proc_macro2::TokenStream;
use quote::quote;
use syn::meta::ParseNestedMeta;
use syn::parse::Parser;
use syn::{Expr, ItemStruct, LitBool, LitFloat, LitInt, LitStr};

pub(crate) fn expand(arguments: TokenStream, item: TokenStream) -> syn::Result<TokenStream> {
    let agent: ItemStruct = syn::parse2(item)?;
    let mut settings = Vec::new();

    syn::meta::parser(|meta| {
        settings.push(setting(&meta)?);
        Ok(())
    })
    .parse2(arguments)?;

    let name = &agent.ident;
    let (impl_generics, type_generics, where_clause) = agent.generics.split_for_impl();

    Ok(quote! {
        #agent

        #[automatically_derived]
        impl #impl_generics ::laravel_ai::DeclaredSettings for #name #type_generics #where_clause {
            #[allow(clippy::needless_update)]
            fn declared_settings() -> ::laravel_ai::Settings {
                ::laravel_ai::Settings {
                    #(#settings,)*
                    ..::std::default::Default::default()
                }
            }
        }
    })
}

fn setting(meta: &ParseNestedMeta) -> syn::Result<TokenStream> {
    let Some(field) = meta.path.get_ident() else {
        return Err(meta.error("expected a setting such as `model = \"..\"`"));
    };

    let value = match field.to_string().as_str() {
        "model" | "provider" => {
            let text: LitStr = meta.value()?.parse()?;
            quote!(::std::option::Option::Some(::std::string::String::from(#text)))
        }
        "max_steps" | "max_tokens" => {
            let number: LitInt = meta.value()?.parse()?;
            let number: u32 = number.base10_parse()?;
            quote!(::std::option::Option::Some(#number))
        }
        "temperature" | "top_p" => {
            let number: Expr = meta.value()?.parse()?;
            let number = match number {
                Expr::Lit(literal) => match literal.lit {
                    syn::Lit::Float(float) => float.base10_parse::<f64>()?,
                    syn::Lit::Int(int) => int.base10_parse::<f64>()?,
                    other => return Err(syn::Error::new_spanned(other, "expected a number")),
                },
                other => return Err(syn::Error::new_spanned(other, "expected a number")),
            };
            let number = LitFloat::new(&format!("{number:?}f64"), proc_macro2::Span::call_site());
            quote!(::std::option::Option::Some(#number))
        }
        "timeout" => {
            let seconds: LitInt = meta.value()?.parse()?;
            let seconds: u64 = seconds.base10_parse()?;
            quote!(::std::option::Option::Some(::std::time::Duration::from_secs(#seconds)))
        }
        "cache_instructions" | "cache_tool_definitions" => {
            let ttl = if meta.input.peek(syn::Token![=]) {
                let ttl: LitStr = meta.value()?.parse()?;
                match ttl.value().as_str() {
                    "5m" => quote!(::laravel_ai::CacheTtl::FiveMinutes),
                    "1h" => quote!(::laravel_ai::CacheTtl::OneHour),
                    _ => {
                        return Err(syn::Error::new_spanned(
                            ttl,
                            "the cache lasts `\"5m\"` or `\"1h\"`",
                        ));
                    }
                }
            } else {
                quote!(::laravel_ai::CacheTtl::ProviderDefault)
            };
            quote!(::std::option::Option::Some(#ttl))
        }
        "repair_tool_calls" => {
            let repair = if meta.input.peek(syn::Token![=]) {
                meta.value()?.parse::<LitBool>()?.value
            } else {
                true
            };
            quote!(#repair)
        }
        _ => {
            return Err(meta.error(
                "unknown setting: an agent takes `model`, `provider`, `max_steps`, `max_tokens`, `temperature`, \
                 `top_p`, `timeout`, `cache_instructions`, `cache_tool_definitions` and `repair_tool_calls`",
            ));
        }
    };

    Ok(quote!(#field: #value))
}
