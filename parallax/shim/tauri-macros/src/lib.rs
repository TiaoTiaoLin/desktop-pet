//! `#[tauri::command]` and `generate_handler!`, the same as Tauri's to the code
//! that uses them: each command also gets a function that takes JSON arguments,
//! which `tauri::ui::invoke` calls by name.

use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::punctuated::Punctuated;
use syn::{FnArg, ItemFn, Pat, Path, ReturnType, Token, Type, parse_macro_input};

fn camel(name: &str) -> String {
    let mut out = String::new();
    let mut up = false;
    for c in name.chars() {
        match c {
            '_' => up = true,
            c if up => {
                out.extend(c.to_uppercase());
                up = false;
            }
            c => out.push(c),
        }
    }
    out
}

#[proc_macro_attribute]
pub fn command(_: TokenStream, item: TokenStream) -> TokenStream {
    let f = parse_macro_input!(item as ItemFn);
    let (name, vis) = (&f.sig.ident, &f.vis);
    let wrapper = format_ident!("__cmd_{name}");
    let args = f.sig.inputs.iter().map(|a| {
        let FnArg::Typed(a) = a else { panic!("a command takes no self") };
        let Pat::Ident(p) = &*a.pat else { panic!("a command's arguments are plain names") };
        let key = camel(&p.ident.to_string());
        quote!(::tauri::ipc::CommandArg::from_call(&call, #key)?)
    });
    let args: Vec<_> = args.collect();
    // Only a command that says it returns a Result can fail.
    let fails = matches!(&f.sig.output, ReturnType::Type(_, t)
        if matches!(&**t, Type::Path(p) if p.path.segments.last().is_some_and(|s| s.ident == "Result")));
    let reply = if fails { quote!(::tauri::ipc::reply(out)) } else { quote!(::tauri::ipc::reply(Ok::<_, ()>(out))) };
    let body = if f.sig.asyncness.is_some() {
        quote!(::std::result::Result::Ok(::tauri::ipc::Answer::Later(::std::boxed::Box::pin(async move {
            let out = async { ::std::result::Result::<_, String>::Ok(#name(#(#args),*).await) }.await;
            match out { Ok(out) => #reply, Err(e) => Err(::tauri::ipc::Value::String(e)) }
        }))))
    } else {
        quote!({ let out = #name(#(#args),*); ::std::result::Result::Ok(::tauri::ipc::Answer::Now(#reply)) })
    };
    quote! {
        #f
        #[doc(hidden)]
        #[allow(clippy::unit_arg, clippy::let_unit_value)]
        #vis fn #wrapper(call: ::tauri::ipc::Call) -> ::std::result::Result<::tauri::ipc::Answer, String> { #body }
    }
    .into()
}

#[proc_macro]
pub fn generate_handler(input: TokenStream) -> TokenStream {
    let paths = parse_macro_input!(input with Punctuated<Path, Token![,]>::parse_terminated);
    let arms = paths.iter().map(|p| {
        let mut to = p.clone();
        let last = to.segments.last_mut().expect("a path");
        let name = last.ident.to_string();
        last.ident = format_ident!("__cmd_{name}");
        quote!(#name => Some(#to as ::tauri::ipc::Command),)
    });
    quote!(|name: &str| match name { #(#arms)* _ => None }).into()
}
