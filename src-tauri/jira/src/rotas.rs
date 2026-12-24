//! Todos os endereços da API, num lugar só.

pub const EU: &str = "/rest/api/3/myself";
/// Substitui `/rest/api/3/search`, que a Atlassian descontinuou.
pub const BUSCA: &str = "/rest/api/3/search/jql";

pub fn comentarios(ticket: &str) -> String {
    format!("/rest/api/3/issue/{ticket}/comment")
}

/// Público: diz o `cloudId` do site.
pub fn identidade(site: &str) -> String {
    format!("https://{site}/_edge/tenant_info")
}

/// Token sem escopos fala direto com o site.
pub fn base_direta(site: &str) -> String {
    format!("https://{site}")
}

/// Token com escopos só funciona por este endereço.
pub fn base_com_escopos(cloud_id: &str) -> String {
    format!("https://api.atlassian.com/ex/jira/{cloud_id}")
}
