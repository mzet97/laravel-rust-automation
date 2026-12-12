import { Head, Link } from '@inertiajs/react';
import AppLayout from '@/layouts/AppLayout';

interface ExecutionRow {
    id: number;
    workflow_id: number;
    workflow_version_id: number;
    status: string;
    trigger_kind: string;
    created_at: string;
    finished_at: string | null;
}

interface ExecutionsIndexProps {
    executions: ExecutionRow[];
}

export default function ExecutionsIndex({ executions }: ExecutionsIndexProps) {
    return (
        <AppLayout title="Executions">
            <Head title="Executions" />
            <div className="overflow-x-auto rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
                <table className="w-full text-left text-xs">
                    <thead className="border-b border-zinc-200 text-zinc-500 dark:border-zinc-800">
                        <tr>
                            <th className="px-4 py-3">Execution</th>
                            <th className="px-4 py-3">Workflow</th>
                            <th className="px-4 py-3">Trigger</th>
                            <th className="px-4 py-3">Status</th>
                            <th className="px-4 py-3">Created</th>
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-zinc-200 dark:divide-zinc-800">
                        {executions.map((ex) => (
                            <tr key={ex.id}>
                                <td className="px-4 py-2.5">
                                    <Link
                                        href={`/executions/${ex.id}`}
                                        className="font-mono text-emerald-500 hover:underline"
                                    >
                                        #{ex.id}
                                    </Link>
                                </td>
                                <td className="px-4 py-2.5">Workflow #{ex.workflow_id}</td>
                                <td className="px-4 py-2.5 font-mono">{ex.trigger_kind}</td>
                                <td className="px-4 py-2.5 font-mono">{ex.status}</td>
                                <td className="px-4 py-2.5 text-zinc-500">{ex.created_at}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
        </AppLayout>
    );
}
