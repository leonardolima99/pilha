pub type Resultado<T> = Result<T, Erro>;

/// As frases podem ir direto para a tela. Nenhuma inclui o token.
#[derive(Debug, thiserror::Error)]
pub enum Erro {
    #[error("O Jira recusou o acesso. Confira o e-mail, o token e as permissões dele.")]
    Acesso,
    #[error("O Jira não encontrou este item, ou você não tem acesso a ele.")]
    NaoEncontrado,
    #[error("O Jira pediu uma pausa. Tente de novo em {0} s.")]
    Limite(u64),
    #[error("O Jira respondeu com erro {status}. {motivo}")]
    Recusado { status: u16, motivo: String },
    #[error("Sem conexão com o Jira.")]
    Rede,
    /// Só em escrita: o pedido saiu, mas a confirmação não chegou.
    #[error("O Jira não confirmou o recebimento. Confira no ticket antes de enviar de novo.")]
    Incerto,
    /// O sinal de que a API mudou: corrigir em `tipos.rs`.
    #[error("O Jira mudou o formato de {onde}: {motivo}")]
    Formato { onde: String, motivo: String },
    #[error("Endereço inválido: {0}. Use algo como empresa.atlassian.net.")]
    Site(String),
}
