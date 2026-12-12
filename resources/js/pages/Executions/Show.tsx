import { Head, router } from '@inertiajs/react';
import AppLayout from '@/layouts/AppLayout';

interface ExecutionDetail {
    id: number;
    workflow_id: number;
    workflow_version_id: number;
    status: string;
    trigger_kind: string;
    input_json: string;
    output_json: string | null;
    error_message: string | null;
}

interface NodeExecutionRow {
    id: number;
    node_id: string;
    node_type: string;
    step_key: string;
    status: string;
    attempts: number;
    output_port: string | null;
    input_json: string | null;
    output_json: string | null;
    error_message: string | null;
}

interface ExecutionShowProps {
    execution: ExecutionDetail;
    nodeExecutions: NodeExecutionRow[];
    canCancel: boolean;
}

export default function ExecutionShow({ execution, nodeExecutions, canCancel }: ExecutionShowProps) {
    const isTerminal = ['completed', 'failed', 'cancelled', 'timed_out'].includes(execution.status);

    return (
        <AppLayout title={`Execution #${execution.id}`}>
            <Head title={`Execution #${execution.id}`} />

            <div className="mb-6 flex flex-wrap items-center justify-between gap-4 rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                <div className="space-y-1 text-xs">
                    <p>
                        Status: <span className="font-mono text-emerald-400">{execution.status}</span>
                    </p>
                    {execution.error_message && <p className="text-red-400">Error: {execution.error_message}</p>}
                </div>
                {canCancel && !isTerminal && (
                    <button
                        type="button"
                        onClick={() => router.post(`/executions/${execution.id}/cancellations`)}
                        className="rounded-md border border-red-500/50 px-3 py-1.5 text-xs text-red-400"
                    >
                        Cancel Execution
                    </button>
                )}
            </div>

            <section className="space-y-3">
                <h2 className="text-sm font-medium">Node Timeline</h2>
                {nodeExecutions.map((node) => (
                    <div
                        key={node.id}
                        className="rounded-lg border border-zinc-200 bg-white p-4 text-xs dark:border-zinc-800 dark:bg-zinc-900"
                    >
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <span className="font-mono font-semibold">
                                {node.node_id} ({node.node_type})
                            </span>
                            <span className="font-mono text-emerald-400">
                                {node.status} · attempts: {node.attempts}
                                {node.output_port ? ` · port: ${node.output_port}` : ''}
                            </span>
                        </div>
                        {node.error_message && <p className="mt-2 text-red-400">{node.error_message}</p>}
                        {node.output_json && (
                            <pre className="mt-2 overflow-x-auto rounded bg-zinc-950 p-2 font-mono text-[11px] text-zinc-300">
                                {node.output_json}
                            </pre>
                        )}
                    </div>
                ))}
            </section>
        </AppLayout>
    );
}
