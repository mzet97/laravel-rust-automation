import { Link, router, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useState } from 'react';
import { translate } from '@/i18n/messages';
import type { SharedProps } from '@/types/shared';

interface AppLayoutProps {
    title: string;
    fullBleed?: boolean;
    children: ReactNode;
}

export default function AppLayout({ title, fullBleed = false, children }: AppLayoutProps) {
    const { props } = usePage<SharedProps>();
    const [dark, setDark] = useState(true);

    useEffect(() => {
        const stored = window.localStorage.getItem('lra-theme');
        const isDark = stored ? stored === 'dark' : true;
        setDark(isDark);
        document.documentElement.classList.toggle('dark', isDark);
    }, []);

    function toggleTheme() {
        const next = !dark;
        setDark(next);
        window.localStorage.setItem('lra-theme', next ? 'dark' : 'light');
        document.documentElement.classList.toggle('dark', next);
    }

    function switchOrganization(organizationId: number) {
        router.post('/organizations/switch', { organization_id: organizationId });
    }

    function switchLocale(locale: string) {
        router.patch('/preferences/locale', { locale });
    }

    function logout() {
        router.post('/logout');
    }

    const canReadAudit = props.permissions.includes('audit.read');

    return (
        <div
            className={
                fullBleed
                    ? 'flex h-screen flex-col overflow-hidden bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100'
                    : 'min-h-screen bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100'
            }
        >
            <header className="shrink-0 border-b border-zinc-200 bg-white/95 backdrop-blur dark:border-zinc-800 dark:bg-zinc-900/95">
                <div className="flex w-full items-center justify-between gap-4 px-4 py-2">
                    <div className="flex min-w-0 items-center gap-4">
                        <Link
                            href="/dashboard"
                            className="shrink-0 whitespace-nowrap text-sm font-semibold tracking-tight text-emerald-600 dark:text-emerald-400"
                        >
                            {props.name}
                        </Link>
                        <nav
                            aria-label="Primary"
                            className="flex items-center gap-3 overflow-x-auto whitespace-nowrap text-xs text-zinc-600 dark:text-zinc-300"
                        >
                            <Link href="/dashboard" className="hover:text-emerald-500">
                                {translate(props.locale, 'nav.dashboard')}
                            </Link>
                            <Link href="/workflows" className="hover:text-emerald-500">
                                {translate(props.locale, 'nav.workflows')}
                            </Link>
                            <Link href="/templates" className="hover:text-emerald-500">
                                {translate(props.locale, 'nav.templates')}
                            </Link>
                            <Link href="/executions" className="hover:text-emerald-500">
                                {translate(props.locale, 'nav.executions')}
                            </Link>
                            <Link href="/approvals" className="hover:text-emerald-500">
                                {translate(props.locale, 'nav.approvals')}
                            </Link>
                            <Link href="/integrations" className="hover:text-emerald-500">
                                {translate(props.locale, 'nav.integrations')}
                            </Link>
                            <Link href="/organizations" className="hover:text-emerald-500">
                                {translate(props.locale, 'nav.organizations')}
                            </Link>
                            <Link href="/credentials" className="hover:text-emerald-500">
                                {translate(props.locale, 'nav.credentials')}
                            </Link>
                            {canReadAudit && (
                                <Link href="/audit-logs" className="hover:text-emerald-500">
                                    {translate(props.locale, 'nav.audit')}
                                </Link>
                            )}
                            {canReadAudit && (
                                <Link href="/admin/health" className="hover:text-emerald-500">
                                    {translate(props.locale, 'nav.admin_health')}
                                </Link>
                            )}
                            <Link href="/docs" className="hover:text-emerald-500">
                                {translate(props.locale, 'nav.docs')}
                            </Link>
                            <Link href="/settings" className="hover:text-emerald-500">
                                {translate(props.locale, 'nav.settings')}
                            </Link>
                        </nav>
                    </div>

                    <div className="flex shrink-0 items-center gap-2 text-xs">
                        {props.active_tenant && props.organizations.length > 0 && (
                            <select
                                aria-label="Active organization"
                                value={props.active_tenant.id}
                                onChange={(e) => switchOrganization(Number(e.target.value))}
                                className="max-w-48 truncate rounded-md border border-zinc-300 bg-white px-2 py-1 dark:border-zinc-700 dark:bg-zinc-950"
                            >
                                {props.organizations.map((org) => (
                                    <option key={org.id} value={org.id}>
                                        {org.name} ({org.role})
                                    </option>
                                ))}
                            </select>
                        )}

                        <select
                            aria-label="Language"
                            value={props.locale}
                            onChange={(e) => switchLocale(e.target.value)}
                            className="rounded-md border border-zinc-300 bg-white px-2 py-1 dark:border-zinc-700 dark:bg-zinc-950"
                        >
                            <option value="en-US">en-US</option>
                            <option value="pt-BR">pt-BR</option>
                        </select>

                        <button
                            type="button"
                            onClick={toggleTheme}
                            className="rounded-md border border-zinc-300 px-2 py-1 hover:border-emerald-500 dark:border-zinc-700"
                        >
                            {dark ? translate(props.locale, 'theme.light') : translate(props.locale, 'theme.dark')}
                        </button>

                        <button
                            type="button"
                            onClick={logout}
                            className="rounded-md border border-zinc-300 px-2 py-1 text-zinc-700 hover:border-red-500 hover:text-red-500 dark:border-zinc-700 dark:text-zinc-300"
                        >
                            {translate(props.locale, 'nav.logout')}
                        </button>
                    </div>
                </div>
            </header>

            {fullBleed ? (
                <main className="relative flex min-h-0 flex-1 flex-col overflow-hidden">
                    {props.status && (
                        <div
                            role="status"
                            className="shrink-0 border-b border-emerald-500/40 bg-emerald-500/10 px-4 py-1.5 text-xs text-emerald-700 dark:text-emerald-300"
                        >
                            {props.status}
                        </div>
                    )}
                    {children}
                </main>
            ) : (
                <main className="mx-auto w-full max-w-[1600px] px-6 py-6">
                    <div className="mb-6 flex items-baseline justify-between gap-4">
                        <h1 className="text-2xl font-semibold tracking-tight">{title}</h1>
                        {props.active_tenant && (
                            <span className="rounded-full border border-emerald-500/30 bg-emerald-500/10 px-3 py-0.5 text-xs text-emerald-600 dark:text-emerald-300">
                                {props.active_tenant.name} · {props.active_tenant.role}
                            </span>
                        )}
                    </div>

                    {props.status && (
                        <div
                            role="status"
                            className="mb-6 rounded-md border border-emerald-500/40 bg-emerald-500/10 px-4 py-2 text-sm text-emerald-700 dark:text-emerald-300"
                        >
                            {props.status}
                        </div>
                    )}

                    {children}
                </main>
            )}
        </div>
    );
}
