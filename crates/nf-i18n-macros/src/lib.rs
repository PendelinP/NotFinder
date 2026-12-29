//! `tf!`, used through `nf_i18n::tf!`.

mod literal;

use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

/// `format!` for a text that can be translated:
///
/// ```ignore
/// tf!("Couldn’t open “{name}”: {}", error.kind())
/// ```
///
/// It takes what `format!` takes. In English it is `format!`; in another
/// language the values go into the translated text, which names them in any
/// order (`{name}`), or by number (`{0}`) where the English text has `{}`.
#[proc_macro]
pub fn tf(input: TokenStream) -> TokenStream {
    expand(input.clone()).unwrap_or_else(|message| {
        let span = input.into_iter().next().map(|t| t.span());
        compile_error(&message, span.unwrap_or_else(Span::call_site))
    })
}

fn expand(input: TokenStream) -> Result<TokenStream, String> {
    let mut args = split_at_commas(input.clone()).into_iter();
    let text = args.next().and_then(|first| {
        let mut tokens = first.into_iter();
        match (tokens.next(), tokens.next()) {
            (Some(TokenTree::Literal(literal)), None) => Some(literal),
            _ => None,
        }
    });
    let text = text.ok_or("tf! needs a string literal first")?;
    let key = literal::unescape(&text.to_string()).ok_or("tf! needs a string literal first")?;

    let mut positional = Vec::new();
    let mut named = Vec::new();
    for arg in args {
        let tokens: Vec<TokenTree> = arg.into_iter().collect();
        match tokens.as_slice() {
            [TokenTree::Ident(name), TokenTree::Punct(eq), value @ ..]
                if eq.as_char() == '=' && eq.spacing() == Spacing::Alone =>
            {
                named.push((name.to_string(), stream(value)));
            }
            [] => {}
            value => positional.push(stream(value)),
        }
    }

    // One `format!` per placeholder, each with its own value and format.
    let mut next = 0;
    let mut values = Vec::new();
    for place in literal::placeholders(&key) {
        let number = if place.name.is_empty() {
            next += 1;
            Some(next - 1)
        } else {
            place.name.parse::<usize>().ok()
        };
        let value = match number {
            Some(n) => positional
                .get(n)
                .cloned()
                .ok_or("tf! has more placeholders than values")?,
            None => named
                .iter()
                .find(|(name, _)| *name == place.name)
                .map(|(_, value)| value.clone())
                .unwrap_or_else(|| {
                    let span = Span::call_site().located_at(text.span());
                    TokenTree::Ident(Ident::new(&place.name, span)).into()
                }),
        };
        let spec = if place.spec.is_empty() {
            "{}".to_string()
        } else {
            format!("{{:{}}}", place.spec)
        };
        let mut format_args: TokenStream = TokenTree::Literal(Literal::string(&spec)).into();
        format_args.extend([punct(',')]);
        format_args.extend(value);
        let mut pair: TokenStream = TokenTree::Literal(Literal::string(&place.name)).into();
        pair.extend([punct(',')]);
        pair.extend(call("::std::format!", format_args));
        values.extend([group(Delimiter::Parenthesis, pair), punct(',')]);
    }

    // match translation("…") { None => format!(…), Some(t) => fill(t, &[…]) }
    let mut fill_args: TokenStream = "translated, &".parse().unwrap();
    fill_args.extend([group(Delimiter::Bracket, values.into_iter().collect())]);
    let mut arms: TokenStream = "::std::option::Option::None =>".parse().unwrap();
    arms.extend(call("::std::format!", input));
    arms.extend::<TokenStream>(
        ", ::std::option::Option::Some(translated) =>"
            .parse()
            .unwrap(),
    );
    arms.extend(call("::nf_i18n::fill", fill_args));
    let mut out: TokenStream = "match".parse().unwrap();
    out.extend(call(
        "::nf_i18n::translation",
        TokenTree::Literal(Literal::string(&key)).into(),
    ));
    out.extend([group(Delimiter::Brace, arms)]);
    // In braces, so that `tf!(…).into()` and `&tf!(…)` see one expression.
    Ok(group(Delimiter::Brace, out).into())
}

fn split_at_commas(input: TokenStream) -> Vec<TokenStream> {
    let mut parts = vec![TokenStream::new()];
    for token in input {
        match &token {
            TokenTree::Punct(p) if p.as_char() == ',' => parts.push(TokenStream::new()),
            _ => parts.last_mut().unwrap().extend([token]),
        }
    }
    parts
}

fn stream(tokens: &[TokenTree]) -> TokenStream {
    tokens.iter().cloned().collect()
}

fn punct(c: char) -> TokenTree {
    TokenTree::Punct(Punct::new(c, Spacing::Alone))
}

fn group(delimiter: Delimiter, inner: TokenStream) -> TokenTree {
    TokenTree::Group(Group::new(delimiter, inner))
}

fn call(path: &str, args: TokenStream) -> TokenStream {
    let mut out: TokenStream = path.parse().unwrap();
    out.extend([group(Delimiter::Parenthesis, args)]);
    out
}

fn compile_error(message: &str, span: Span) -> TokenStream {
    let mut out: TokenStream = call(
        "::std::compile_error!",
        TokenTree::Literal(Literal::string(message)).into(),
    );
    out = out
        .into_iter()
        .map(|mut token| {
            token.set_span(span);
            token
        })
        .collect();
    out
}
