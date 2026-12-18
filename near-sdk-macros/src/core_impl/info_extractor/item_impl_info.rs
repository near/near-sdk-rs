use crate::ImplItemMethodInfo;
use proc_macro2::{Span, TokenStream, TokenTree};
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::{Error, ImplItem, ItemImpl, Type};

/// Information extracted from `impl` section.
pub struct ItemImplInfo {
    /// The type for which this `impl` is written.
    pub ty: Type,
    /// Info extracted for each public method.
    pub methods: Vec<ImplItemMethodInfo>,
}

impl ItemImplInfo {
    pub fn new(original: &mut ItemImpl) -> syn::Result<Self> {
        if !original.generics.params.is_empty() {
            return Err(Error::new(
                original.generics.params.span(),
                "Impl type parameters are not supported for smart contracts.",
            ));
        }
        let ty = (*original.self_ty.as_ref()).clone();
        let trait_ = original.trait_.as_ref().map(|(_not, path, _for)| path);
        if let Some(span) = trait_.and_then(|path| macro_with_self(path.to_token_stream())) {
            return Err(Error::new(
                span,
                "A macro in the trait path of a contract impl can't use `Self`. Name the type \
                 instead.",
            ));
        }

        let mut methods = vec![];
        let mut errors = vec![];
        for subitem in &mut original.items {
            if let ImplItem::Fn(m) = subitem {
                match ImplItemMethodInfo::new(m, trait_.cloned(), ty.clone()) {
                    Ok(Some(method_info)) => methods.push(method_info),
                    Ok(None) => {} // do nothing
                    Err(e) => errors.push(e),
                }
            }
        }

        if !errors.is_empty() {
            // Combine all errors into one
            let combined_error = errors.into_iter().reduce(|mut l, r| {
                l.combine(r);
                l
            });
            return Err(combined_error.unwrap());
        }

        Ok(Self { ty, methods })
    }
}

/// The input of the first macro invocation in `tokens` that mentions `Self`.
fn macro_with_self(tokens: TokenStream) -> Option<Span> {
    let mut after_bang = false;
    tokens.into_iter().find_map(|tree| {
        let found = match &tree {
            TokenTree::Group(group) if after_bang && mentions_self(group.stream()) => {
                Some(group.span())
            }
            TokenTree::Group(group) => macro_with_self(group.stream()),
            _ => None,
        };
        after_bang = matches!(&tree, TokenTree::Punct(punct) if punct.as_char() == '!');
        found
    })
}

fn mentions_self(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => ident == "Self",
        TokenTree::Group(group) => mentions_self(group.stream()),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::ItemImplInfo;

    #[test]
    fn self_in_a_trait_path_macro_is_rejected() {
        let new = |item: &str| ItemImplInfo::new(&mut syn::parse_str(item).unwrap());
        assert!(new("impl Factory<(tag!(Self), u8)> for C {}").is_err());
        assert!(new("impl Factory<Vec<Self>, tag!(C)> for C {}").is_ok());
    }
}
