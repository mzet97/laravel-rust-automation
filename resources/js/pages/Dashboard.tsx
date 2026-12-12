import { Head, usePage } from '@inertiajs/react';
import { translate } from '@/i18n/messages';
import AppLayout from '@/layouts/AppLayout';
import type { SharedProps } from '@/types/shared';

interface AuditRow {
    id: number;
    action: string;
    target_type: string;
    target_id: number | null;
    created_at: string;
}

interface DashboardProps {
    stats: {
        members: number;
        credentials: number;
        workflows: number;
        executions: number;
    };
    recentAudit: AuditRow[];
}

export default function Dashboard({ stats, recentAudit }: DashboardProps) {
    const { props } = usePage<SharedProps>();
    const title = translate(props.locale, 'dashboard.title');

    return (
        <AppLayout title={title}>
            <Head title={title} />
            <div className="grid gap-4 sm:grid-cols-4">
                <div className="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <p className="text-xs text-zinc-500 dark:text-zinc-400">
                        {translate(props.locale, 'dashboard.members')}
                    </p>
                    <p className="mt-2 text-2xl font-semibold">{stats.members}</p>
                </div>
                <div className="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <p className="text-xs text-zinc-500 dark:text-zinc-400">
                        {translate(props.locale, 'dashboard.credentials')}
                    </p>
                    <p className="mt-2 text-2xl font-semibold">{stats.credentials}</p>
                </div>
                <div className="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <p className="text-xs text-zinc-500 dark:text-zinc-400">
                        {translate(props.locale, 'dashboard.workflows')}
                    </p>
                    <p className="mt-2 text-2xl font-semibold text-zinc-400">{stats.workflows}</p>
                </div>
                <div className="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <p className="text-xs text-zinc-500 dark:text-zinc-400">
                        {translate(props.locale, 'dashboard.executions')}
                    </p>
                    <p className="mt-2 text-2xl font-semibold text-zinc-400">{stats.executions}</p>
                </div>
            </div>

            {recentAudit.length > 0 && (
                <section className="mt-8 rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-sm font-medium">{translate(props.locale, 'dashboard.recent_audit')}</h2>
                    <ul className="mt-3 divide-y divide-zinc-200 text-xs dark:divide-zinc-800">
                        {recentAudit.map((entry) => (
                            <li key={entry.id} className="flex items-center justify-between py-2">
                                <span className="font-mono text-emerald-600 dark:text-emerald-400">{entry.action}</span>
                                <span className="text-zinc-500">{entry.target_type}</span>
                            </li>
                        ))}
                    </ul>
                </section>
            )}
        </AppLayout>
    );
}
