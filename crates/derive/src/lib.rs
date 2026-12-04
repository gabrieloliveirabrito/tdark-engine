use proc_macro::TokenStream;
use quote::quote;
use syn::{DeriveInput, parse_macro_input};

/// Field metadata used by the editor; base fields expose composition, not inheritance.
#[proc_macro_derive(SceneType, attributes(base, inspect, component))]
pub fn scene_type(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = input.ident;
    let fields = match input.data {
        syn::Data::Struct(s) => s
            .fields
            .into_iter()
            .filter_map(|f| {
                let id = f.ident?;
                let kind = if f.attrs.iter().any(|a| a.path().is_ident("base")) {
                    "base"
                } else if f.attrs.iter().any(|a| a.path().is_ident("component")) {
                    "component"
                } else {
                    "inspect"
                };
                let ty = f.ty;
                Some(quote! { (stringify!(#id), stringify!(#ty), #kind) })
            })
            .collect::<Vec<_>>(),
        _ => {
            return syn::Error::new_spanned(name, "SceneType requires a struct")
                .to_compile_error()
                .into();
        }
    };
    let (impl_g, ty_g, where_c) = input.generics.split_for_impl();
    quote! {
        impl #impl_g tdark_core::SceneType for #name #ty_g #where_c {
            fn scene_type_name() -> &'static str { stringify!(#name) }
            fn fields() -> &'static [(&'static str, &'static str, &'static str)] { &[#(#fields),*] }
        }
    }
    .into()
}
