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
    const form = useForm({ name: '', description: '' });

    function submit(e: FormEvent) {
        e.preventDefault();
        form.post('/workflows', { onSuccess: () => form.reset() });
    }

    return (
        <AppLayout title="Workflows">
            <Head title="Workflows" />

            {canCreate && (
                <section className="mb-6 rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-sm font-medium">Create workflow</h2>
                    <form onSubmit={submit} className="mt-3 grid gap-3 sm:grid-cols-3">
                        <input
                            type="text"
                            required
                            placeholder="Customer Onboarding"
                            value={form.data.name}
                            onChange={(e) => form.setData('name', e.target.value)}
                            className="rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-sm dark:border-zinc-700"
                        />
                        <input
                            type="text"
                            placeholder="Optional description"
                            value={form.data.description}
                            onChange={(e) => form.setData('description', e.target.value)}
                            className="rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-sm dark:border-zinc-700"
                        />
                        <button
                            type="submit"
                            disabled={form.processing}
                            className="rounded-md bg-emerald-500 px-4 py-1.5 text-xs font-medium text-zinc-950"
                        >
                            Create Draft
                        </button>
                    </form>
                </section>
            )}

            <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                {workflows.length === 0 ? (
                    <p className="text-sm text-zinc-500">No workflows in this organization yet.</p>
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
