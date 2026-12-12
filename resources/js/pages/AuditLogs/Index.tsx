import { Head, usePage } from '@inertiajs/react';
import { translate } from '@/i18n/messages';
import AppLayout from '@/layouts/AppLayout';
import type { SharedProps } from '@/types/shared';

interface AuditEntry {
    id: number;
    actor_user_id: number | null;
    action: string;
    target_type: string;
    target_id: number | null;
    metadata_json: string | null;
    created_at: string;
}

interface AuditLogsProps {
    logs: AuditEntry[];
}

export default function AuditLogsIndex({ logs }: AuditLogsProps) {
    const { props } = usePage<SharedProps>();
    const title = translate(props.locale, 'audit.title');

    return (
        <AppLayout title={title}>
            <Head title={title} />
            <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
                <table className="w-full text-left text-xs">
                    <thead className="border-b border-zinc-200 text-zinc-500 dark:border-zinc-800">
                        <tr>
                            <th className="px-4 py-3">Action</th>
                            <th className="px-4 py-3">Target</th>
                            <th className="px-4 py-3">Actor</th>
                            <th className="px-4 py-3">Metadata</th>
                            <th className="px-4 py-3">Timestamp</th>
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-zinc-200 dark:divide-zinc-800">
                        {logs.map((entry) => (
                            <tr key={entry.id}>
                                <td className="px-4 py-2.5 font-mono text-emerald-500">{entry.action}</td>
                                <td className="px-4 py-2.5">
                                    {entry.target_type}
                                    {entry.target_id ? ` #${entry.target_id}` : ''}
                                </td>
                                <td className="px-4 py-2.5">{entry.actor_user_id ?? 'system'}</td>
                                <td className="px-4 py-2.5 font-mono text-zinc-400">{entry.metadata_json ?? '—'}</td>
                                <td className="px-4 py-2.5 text-zinc-500">{entry.created_at}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
        </AppLayout>
    );
}
