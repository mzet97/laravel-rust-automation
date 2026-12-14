import { Head, Link, router, usePage } from '@inertiajs/react';
import { translate } from '@/i18n/messages';
import AppLayout from '@/layouts/AppLayout';
import type { SharedProps } from '@/types/shared';

interface SettingsProps {
    profile: {
        id: number;
        name: string;
        email: string;
        locale: string;
        mfa_enabled: boolean;
        email_verified: boolean;
    };
    security: {
        rls_forced_tables: number;
        rls_expected_tables: number;
        ssrf_allowlist_entries: number;
        ssrf_default_policy: string;
    };
}

export default function SettingsIndex({ profile, security }: SettingsProps) {
    const { props } = usePage<SharedProps>();
    const title = translate(props.locale, 'settings.title');

    function updateLocale(locale: string) {
        router.patch('/preferences/locale', { locale });
    }

    return (
        <AppLayout title={title}>
            <Head title={title} />

            <div className="grid gap-6 lg:grid-cols-2">
                <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-sm font-semibold">Account & Authentication</h2>
                    <dl className="mt-4 space-y-2 text-xs">
                        <div className="flex justify-between">
                            <dt className="text-zinc-400">Name</dt>
                            <dd className="font-medium">{profile.name}</dd>
                        </div>
                        <div className="flex justify-between">
                            <dt className="text-zinc-400">Email</dt>
                            <dd className="font-mono">{profile.email}</dd>
                        </div>
                        <div className="flex justify-between">
                            <dt className="text-zinc-400">TOTP MFA (Mandatory)</dt>
                            <dd className={profile.mfa_enabled ? 'text-emerald-400' : 'text-amber-400'}>
                                {profile.mfa_enabled ? 'Enabled & Verified' : 'Setup Required'}
                            </dd>
                        </div>
                        <div className="flex items-center justify-between pt-2">
                            <dt className="text-zinc-400">Preferred Language</dt>
                            <dd className="flex gap-2">
                                {(['en-US', 'pt-BR'] as const).map((loc) => (
                                    <button
                                        key={loc}
                                        type="button"
                                        onClick={() => updateLocale(loc)}
                                        className={`rounded px-2.5 py-1 text-xs ${
                                            profile.locale === loc
                                                ? 'bg-emerald-500 font-medium text-zinc-950'
                                                : 'border border-zinc-700 text-zinc-300'
                                        }`}
                                    >
                                        {loc}
                                    </button>
                                ))}
                            </dd>
                        </div>
                    </dl>
                </section>

                <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-sm font-semibold">Active Tenant & Typed RBAC Permissions</h2>
                    {props.active_tenant && (
                        <p className="mt-2 text-xs text-zinc-400">
                            Organization: <strong className="text-zinc-200">{props.active_tenant.name}</strong> · Role:{' '}
                            <span className="font-mono text-emerald-400">{props.active_tenant.role}</span>
                        </p>
                    )}
                    <div className="mt-3 flex flex-wrap gap-1.5">
                        {props.permissions.map((perm) => (
                            <span
                                key={perm}
                                className="rounded bg-zinc-800 px-2 py-0.5 font-mono text-[11px] text-zinc-300"
                            >
                                {perm}
                            </span>
                        ))}
                    </div>
                    <div className="mt-4">
                        <Link href="/organizations" className="text-xs text-emerald-400 hover:underline">
                            Manage organizations & member roles →
                        </Link>
                    </div>
                </section>

                <section className="rounded-lg border border-zinc-200 bg-white p-5 lg:col-span-2 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-sm font-semibold">Defense-in-Depth Security Controls</h2>
                    <div className="mt-4 grid gap-4 sm:grid-cols-2">
                        <div className="rounded-md border border-zinc-800 bg-zinc-950/60 p-4 text-xs">
                            <div className="font-medium text-emerald-400">PostgreSQL Row-Level Security (RLS)</div>
                            <p className="mt-1 text-zinc-400">
                                Enforced & forced on{' '}
                                <strong className="text-zinc-100">
                                    {security.rls_forced_tables}/{security.rls_expected_tables}
                                </strong>{' '}
                                tenant tables via connection-pool-safe <code className="font-mono">SET LOCAL</code> +{' '}
                                <code className="font-mono">NOBYPASSRLS</code> guard role.
                            </p>
                        </div>
                        <div className="rounded-md border border-zinc-800 bg-zinc-950/60 p-4 text-xs">
                            <div className="font-medium text-emerald-400">Outbound SSRF Policy</div>
                            <p className="mt-1 text-zinc-400">
                                {security.ssrf_default_policy}. Operator allowlist entries:{' '}
                                <strong className="text-zinc-100">{security.ssrf_allowlist_entries}</strong>.
                            </p>
                        </div>
                    </div>
                </section>
            </div>
        </AppLayout>
    );
}
