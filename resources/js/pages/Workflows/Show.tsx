import { Head, Link, router, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import AppLayout from '@/layouts/AppLayout';

interface WorkflowRecord {
    id: number;
    name: string;
    description: string | null;
    status: string;
    draft_definition_json: string;
    published_version_id: number | null;
}

interface VersionRecord {
    id: number;
    version_number: number;
    definition_sha256: string;
    created_at: string;
}

interface ExecutionSummary {
    id: number;
    status: string;
    trigger_kind: string;
    created_at: string;
}

interface WorkflowShowProps {
    workflow: WorkflowRecord;
    versions: VersionRecord[];
    executions: ExecutionSummary[];
    canUpdate: boolean;
    canPublish: boolean;
    canExecute: boolean;
}

export default function WorkflowShow({
    workflow,
    versions,
    executions,
    canUpdate,
    canPublish,
    canExecute,
}: WorkflowShowProps) {
    const draftForm = useForm({
        name: workflow.name,
        description: workflow.description ?? '',
        draft_definition_json: workflow.draft_definition_json,
    });
    const execForm = useForm({ input_json: '{}' });

    function saveDraft(e: FormEvent) {
        e.preventDefault();
        draftForm.put(`/workflows/${workflow.id}`);
    }

    function publish() {
        router.post(`/workflows/${workflow.id}/publications`);
    }

    function execute(e: FormEvent) {
        e.preventDefault();
        execForm.post(`/workflows/${workflow.id}/executions`);
    }

    return (
        <AppLayout title={workflow.name}>
            <Head title={workflow.name} />

            <div className="grid gap-6 lg:grid-cols-3">
                <section className="rounded-lg border border-zinc-200 bg-white p-5 lg:col-span-2 dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="flex items-center justify-between">
                        <h2 className="text-sm font-medium">Declarative DAG Definition (v1 JSON)</h2>
                        {canPublish && (
                            <button
                                type="button"
                                onClick={publish}
                                className="rounded-md bg-emerald-500 px-3 py-1.5 text-xs font-medium text-zinc-950"
                            >
                                Validate & Publish
                            </button>
                        )}
                    </div>

                    <form onSubmit={saveDraft} className="mt-4 space-y-3">
                        <input
                            type="text"
                            required
                            disabled={!canUpdate}
                            value={draftForm.data.name}
                            onChange={(e) => draftForm.setData('name', e.target.value)}
                            className="w-full rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-sm dark:border-zinc-700"
                        />
                        <textarea
                            rows={16}
                            disabled={!canUpdate}
                            value={draftForm.data.draft_definition_json}
                            onChange={(e) => draftForm.setData('draft_definition_json', e.target.value)}
                            className="w-full rounded-md border border-zinc-300 bg-zinc-950 p-3 font-mono text-xs text-emerald-300 dark:border-zinc-700"
                        />
                        {draftForm.errors.draft_definition_json && (
                            <p className="text-xs text-red-400">{draftForm.errors.draft_definition_json}</p>
                        )}
                        {canUpdate && (
                            <button
                                type="submit"
                                disabled={draftForm.processing}
                                className="rounded-md border border-emerald-500 px-4 py-1.5 text-xs font-medium text-emerald-400"
                            >
                                Save Draft
                            </button>
                        )}
                    </form>
                </section>

                <div className="space-y-6">
                    {canExecute && workflow.published_version_id && (
                        <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                            <h2 className="text-sm font-medium">Manual Execution</h2>
                            <form onSubmit={execute} className="mt-3 space-y-3">
                                <textarea
                                    rows={4}
                                    value={execForm.data.input_json}
                                    onChange={(e) => execForm.setData('input_json', e.target.value)}
                                    className="w-full rounded-md border border-zinc-700 bg-zinc-950 p-2 font-mono text-xs"
                                />
                                {execForm.errors.input_json && (
                                    <p className="text-xs text-red-400">{execForm.errors.input_json}</p>
                                )}
                                <button
                                    type="submit"
                                    disabled={execForm.processing}
                                    className="w-full rounded-md bg-emerald-500 px-3 py-1.5 text-xs font-medium text-zinc-950"
                                >
                                    Execute Published Version
                                </button>
                            </form>
                        </section>
                    )}

                    <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                        <h2 className="text-sm font-medium">Immutable Versions</h2>
                        <ul className="mt-3 space-y-2 text-xs">
                            {versions.map((ver) => (
                                <li key={ver.id} className="flex items-center justify-between">
                                    <span className="font-mono text-emerald-400">v{ver.version_number}</span>
                                    <span className="font-mono text-zinc-500">
                                        {ver.definition_sha256.slice(0, 10)}
                                    </span>
                                </li>
                            ))}
                        </ul>
                    </section>

                    <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                        <h2 className="text-sm font-medium">Recent Executions</h2>
                        <ul className="mt-3 space-y-2 text-xs">
                            {executions.map((ex) => (
                                <li key={ex.id} className="flex items-center justify-between">
                                    <Link href={`/executions/${ex.id}`} className="text-emerald-400 hover:underline">
                                        Run #{ex.id}
                                    </Link>
                                    <span className="font-mono text-zinc-400">{ex.status}</span>
                                </li>
                            ))}
                        </ul>
                    </section>
                </div>
            </div>
        </AppLayout>
    );
}
