import { Head, Link, router, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import AppLayout from '@/layouts/AppLayout';

interface WorkflowItem {
    id: number;
    name: string;
    description: string | null;
    status: string;
    published_version_id: number | null;
    updated_at: string;
}

interface WorkflowsIndexProps {
    workflows: WorkflowItem[];
    canCreate: boolean;
    canDelete: boolean;
}

export default function WorkflowsIndex({ workflows, canCreate, canDelete }: WorkflowsIndexProps) {
    const createForm = useForm({ name: '', description: '' });
    const importForm = useForm({ name: '', bundle_json: '' });

    function submitCreate(e: FormEvent) {
        e.preventDefault();
        createForm.post('/workflows', { onSuccess: () => createForm.reset() });
    }

    function submitImport(e: FormEvent) {
        e.preventDefault();
        importForm.post('/workflows/import', { onSuccess: () => importForm.reset() });
    }

    return (
        <AppLayout title="Workflows">
            <Head title="Workflows" />

            {canCreate && (
                <div className="mb-6 grid gap-6 lg:grid-cols-2">
                    <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                        <h2 className="text-sm font-medium">Create workflow</h2>
                        <form onSubmit={submitCreate} className="mt-3 space-y-3">
                            <input
                                type="text"
                                required
                                placeholder="Customer Onboarding"
                                value={createForm.data.name}
                                onChange={(e) => createForm.setData('name', e.target.value)}
                                className="w-full rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-sm dark:border-zinc-700"
                            />
                            <input
                                type="text"
                                placeholder="Optional description"
                                value={createForm.data.description}
                                onChange={(e) => createForm.setData('description', e.target.value)}
                                className="w-full rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-sm dark:border-zinc-700"
                            />
                            <button
                                type="submit"
                                disabled={createForm.processing}
                                className="rounded-md bg-emerald-500 px-4 py-1.5 text-xs font-medium text-zinc-950"
                            >
                                Create Draft
                            </button>
                        </form>
                    </section>

                    <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                        <h2 className="text-sm font-medium">Import Workflow JSON (as Draft)</h2>
                        <form onSubmit={submitImport} className="mt-3 space-y-3">
                            <input
                                type="text"
                                placeholder="Optional imported name"
                                value={importForm.data.name}
                                onChange={(e) => importForm.setData('name', e.target.value)}
                                className="w-full rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-xs dark:border-zinc-700"
                            />
                            <textarea
                                rows={3}
                                required
                                placeholder='{"format_version":1,"name":"...","definition":{...}}'
                                value={importForm.data.bundle_json}
                                onChange={(e) => importForm.setData('bundle_json', e.target.value)}
                                className="w-full rounded-md border border-zinc-300 bg-zinc-950 p-2 font-mono text-xs text-emerald-300 dark:border-zinc-700"
                            />
                            {importForm.errors.bundle_json && (
                                <p className="text-xs text-red-400">{importForm.errors.bundle_json}</p>
                            )}
                            <button
                                type="submit"
                                disabled={importForm.processing}
                                className="rounded-md border border-emerald-500 px-4 py-1.5 text-xs font-medium text-emerald-400"
                            >
                                Validate & Import Draft
                            </button>
                        </form>
                    </section>
                </div>
            )}

            <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                {workflows.length === 0 ? (
                    <p className="text-sm text-zinc-500">
                        No workflows in this organization yet. Create one above or browse{' '}
                        <Link href="/templates" className="text-emerald-400 hover:underline">
                            starter templates
                        </Link>
                        .
                    </p>
                ) : (
                    <div className="divide-y divide-zinc-200 dark:divide-zinc-800">
                        {workflows.map((wf) => (
                            <div key={wf.id} className="flex flex-wrap items-center justify-between gap-3 py-3">
                                <div>
                                    <Link
                                        href={`/workflows/${wf.id}`}
                                        className="text-sm font-medium text-emerald-500 hover:underline"
                                    >
                                        {wf.name}
                                    </Link>
                                    {wf.description && <p className="text-xs text-zinc-500">{wf.description}</p>}
                                </div>
                                <div className="flex items-center gap-3 text-xs">
                                    <span className="rounded bg-zinc-800 px-2 py-0.5 font-mono text-zinc-300">
                                        {wf.status}
                                    </span>
                                    <a
                                        href={`/workflows/${wf.id}/export`}
                                        className="rounded border border-zinc-700 px-2 py-0.5 text-zinc-300 hover:border-emerald-500"
                                    >
                                        Export
                                    </a>
                                    {canDelete && (
                                        <button
                                            type="button"
                                            onClick={() => router.delete(`/workflows/${wf.id}`)}
                                            className="rounded border border-red-500/40 px-2 py-0.5 text-red-400"
                                        >
                                            Delete
                                        </button>
                                    )}
                                </div>
                            </div>
                        ))}
                    </div>
                )}
            </section>
        </AppLayout>
    );
}
