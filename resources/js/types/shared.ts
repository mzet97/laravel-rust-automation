export interface AuthUser {
    id: number;
    name: string;
    email: string;
    mfa_enabled: boolean;
    mfa_verified: boolean;
    locale: string;
}

export interface ActiveTenant {
    id: number;
    name: string;
    slug: string;
    role: string;
}

export interface OrganizationOption {
    id: number;
    name: string;
    slug: string;
    role: string;
}

export interface SharedProps {
    name: string;
    status?: string | null;
    auth?: AuthUser | null;
    active_tenant?: ActiveTenant | null;
    permissions: string[];
    organizations: OrganizationOption[];
    locale: string;
    [key: string]: unknown;
}
