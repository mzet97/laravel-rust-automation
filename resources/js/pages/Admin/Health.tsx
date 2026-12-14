import { Head, Link, usePage } from '@inertiajs/react';
import { translate } from '@/i18n/messages';
import AppLayout from '@/layouts/AppLayout';
import type { SharedProps } from '@/types/shared';

interface AdminHealthProps {
    health: {
        version: string;
        license: string;
        database_connected: boolean;
        rls_forced_tables: number;
        rls_expected_tables: number;
        registered_nodes: number;
        registered_extensions: string[];
        ssrf_allowlist_entries: number;
    };
    metrics: {
        workflows: number;
        executions: number;
        pending_approvals: number;
        active_credentials: number;
        webhooks: number;
        schedules: number;
        audit_events: number;
        ai_calls: number;
        ai_total_tokens: number;
        ai_cost_micro_cents: number;
    };
}

export default function AdminHealth({ health, metrics }: AdminHealthProps) {
    const { props } = usePage<SharedProps>();
    const title = translate(props.locale, 'admin_health.title');
    const rlsHealthy = health.rls_forced_tables >= health.rls_expected_tables;

    return (
        <AppLayout title={title}>
            <Head title={title} />

            <div className="mb-6 grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                <div className="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="text-xs text-zinc-500">PostgreSQL Database</div>
                    <div
                        className={`mt-1 text-lg font-semibold ${
                            health.database_connected ? 'text-emerald-400' : 'text-red-400'
                        }`}
                    >
                        {health.database_connected ? 'Connected' : 'Degraded'}
                    </div>
                </div>
                <div className="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="text-xs text-zinc-500">PostgreSQL RLS Forced Tables</div>
                    <div className={`mt-1 text-lg font-semibold ${rlsHealthy ? 'text-emerald-400' : 'text-amber-400'}`}>
                        {health.rls_forced_tables} / {health.rls_expected_tables}
                    </div>
                </div>
                <div className="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="text-xs text-zinc-500">Registered Automation Nodes</div>
                    <div className="mt-1 text-lg font-semibold">{health.registered_nodes}</div>
                </div>
                <div className="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="text-xs text-zinc-500">Platform Version</div>
                    <div className="mt-1 font-mono text-lg font-semibold">
                        v{health.version} ({health.license})
                    </div>
                </div>
            </div>

            <div className="grid gap-6 lg:grid-cols-2">
                <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-sm font-semibold">Organization Operational Telemetry</h2>
                    <dl className="mt-4 grid grid-cols-2 gap-3 text-xs">
                        <div>
                            <dt className="text-zinc-500">Workflows</dt>
                            <dd className="text-base font-semibold">{metrics.workflows}</dd>
                        </div>
                        <div>
                            <dt className="text-zinc-500">Total Executions</dt>
                            <dd className="text-base font-semibold">{metrics.executions}</dd>
                        </div>
                        <div>
                            <dt className="text-zinc-500">Pending Approvals</dt>
                            <dd className="text-base font-semibold text-amber-400">{metrics.pending_approvals}</dd>
                        </div>
                        <div>
                            <dt className="text-zinc-500">Active Credentials</dt>
                            <dd className="text-base font-semibold">{metrics.active_credentials}</dd>
                        </div>
                        <div>
                            <dt className="text-zinc-500">Webhook Endpoints</dt>
                            <dd className="text-base font-semibold">{metrics.webhooks}</dd>
                        </div>
                        <div>
                            <dt className="text-zinc-500">Cron Schedules</dt>
                            <dd className="text-base font-semibold">{metrics.schedules}</dd>
                        </div>
                        <div>
                            <dt className="text-zinc-500">Audit Events</dt>
                            <dd className="text-base font-semibold">{metrics.audit_events}</dd>
                        </div>
                        <div>
                            <dt className="text-zinc-500">SSRF Allowlist Entries</dt>
                            <dd className="text-base font-semibold">{health.ssrf_allowlist_entries}</dd>
                        </div>
                    </dl>
                </section>

                <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-sm font-semibold">AI Metering (Integer Minor Units)</h2>
                    <dl className="mt-4 space-y-2 text-xs">
                        <div className="flex justify-between">
                            <dt className="text-zinc-400">Metered AI Calls</dt>
                            <dd className="font-mono font-semibold">{metrics.ai_calls}</dd>
                        </div>
                        <div className="flex justify-between">
                            <dt className="text-zinc-400">Total Tokens</dt>
                            <dd className="font-mono font-semibold">{metrics.ai_total_tokens}</dd>
                        </div>
                        <div className="flex justify-between">
                            <dt className="text-zinc-400">Estimated Cost (USD micro-cents)</dt>
                            <dd className="font-mono font-semibold">{metrics.ai_cost_micro_cents}</dd>
                        </div>
                    </dl>

                    <div className="mt-6 flex flex-wrap gap-3 text-xs">
                        <a
                            href="/health/live"
                            target="_blank"
                            rel="noreferrer"
                            className="text-emerald-400 hover:underline"
                        >
                            /health/live
                        </a>
                        <a
                            href="/health/ready"
                            target="_blank"
                            rel="noreferrer"
                            className="text-emerald-400 hover:underline"
                        >
                            /health/ready
                        </a>
                        <Link href="/audit-logs" className="text-emerald-400 hover:underline">
                            Audit Logs →
                        </Link>
                    </div>
                </section>
            </div>
        </AppLayout>
    );
}
