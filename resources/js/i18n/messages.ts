export type Locale = 'en-US' | 'pt-BR';

const MESSAGES = {
    'en-US': {
        'nav.dashboard': 'Dashboard',
        'nav.workflows': 'Workflows',
        'nav.templates': 'Templates',
        'nav.executions': 'Executions',
        'nav.organizations': 'Organizations',
        'nav.credentials': 'Credentials Vault',
        'nav.audit': 'Audit Logs',
        'nav.logout': 'Sign out',
        'theme.light': 'Light',
        'theme.dark': 'Dark',
        'dashboard.title': 'Workspace Overview',
        'dashboard.members': 'Members',
        'dashboard.credentials': 'Active Credentials',
        'dashboard.workflows': 'Workflows',
        'dashboard.executions': 'Executions',
        'dashboard.recent_audit': 'Recent Audit Events',
        'orgs.title': 'Organizations & Members',
        'orgs.create': 'Create organization',
        'orgs.invite': 'Invite member',
        'orgs.accept': 'Accept invitation token',
        'creds.title': 'Encrypted Credential Vault',
        'creds.create': 'Store new credential',
        'creds.rotate': 'Rotate secret',
        'creds.revoke': 'Revoke',
        'creds.notice': 'Secrets are encrypted at rest and never returned to the browser.',
        'audit.title': 'Immutable Audit Log',
    },
    'pt-BR': {
        'nav.dashboard': 'Painel',
        'nav.workflows': 'Workflows',
        'nav.templates': 'Templates',
        'nav.executions': 'Execuções',
        'nav.organizations': 'Organizações',
        'nav.credentials': 'Cofre de Credenciais',
        'nav.audit': 'Logs de Auditoria',
        'nav.logout': 'Sair',
        'theme.light': 'Claro',
        'theme.dark': 'Escuro',
        'dashboard.title': 'Visão Geral do Workspace',
        'dashboard.members': 'Membros',
        'dashboard.credentials': 'Credenciais Ativas',
        'dashboard.workflows': 'Workflows',
        'dashboard.executions': 'Execuções',
        'dashboard.recent_audit': 'Eventos Recentes de Auditoria',
        'orgs.title': 'Organizações e Membros',
        'orgs.create': 'Criar organização',
        'orgs.invite': 'Convidar membro',
        'orgs.accept': 'Aceitar token de convite',
        'creds.title': 'Cofre de Credenciais Criptografadas',
        'creds.create': 'Salvar nova credencial',
        'creds.rotate': 'Rotacionar segredo',
        'creds.revoke': 'Revogar',
        'creds.notice': 'Segredos são criptografados em repouso e nunca retornados ao navegador.',
        'audit.title': 'Log Imutável de Auditoria',
    },
} as const;

export type MessageKey = keyof (typeof MESSAGES)['en-US'];

export function translate(locale: string | undefined, key: MessageKey): string {
    const resolved: Locale = locale === 'pt-BR' ? 'pt-BR' : 'en-US';
    return MESSAGES[resolved][key];
}
