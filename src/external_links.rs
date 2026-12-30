use dioxus::document;

pub(crate) fn is_web_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

pub(crate) fn open_external(url: &str) {
    let url = url.trim();
    if !is_web_url(url) {
        return;
    }
    let Ok(literal) = serde_json::to_string(url) else {
        return;
    };
    document::eval(&format!(
        "(() => {{ const u = {literal}; \
           if (window.open(u, '_blank', 'noopener')) return; \
           const a = document.createElement('a'); \
           a.href = u; a.target = '_blank'; a.rel = 'noopener noreferrer'; \
           document.body.appendChild(a); a.click(); a.remove(); }})();"
    ));
}

#[cfg(test)]
mod tests;
