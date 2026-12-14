import { Head, Link, router, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import AppLayout from '@/layouts/AppLayout';
import { postJson } from '@/lib/csrf';

interface WorkflowItem {
    id: number;
    name: string;
    description: string | null;
    status: string;
    published_version_id: number | null;
    updated_at: string;
}

interface AiPreviewResponse {
    workflow_id?: number;
    error?: string;
    preview?: {
        name: string;
        description: string;
        valid: boolean;
        issues: { code: string; message: string }[];
        definition: { nodes: { id: string; type: string }[]; edges: unknown[] };
    };
}

interface N8nImportResponse {
    workflow_id?: number;
    name?: string;
    status?: string;
    error?: string;
    message?: string;
    report?: {
        converted_nodes: string[];
        unsupported_nodes: string[];
        incompatible_fields: string[];
        unconverted_expressions: string[];
        credentials_to_configure: string[];
        semantic_differences: string[];
    };
}

interface WorkflowsIndexProps {
    workflows: WorkflowItem[];
    canCreate: boolean;
    canDelete: boolean;
}

export default function WorkflowsIndex({ workflows, canCreate, canDelete }: WorkflowsIndexProps) {
    const createForm = useForm({ name: '', description: '' });
    const importForm = useForm({ name: '', bundle_json: '' });

    const [aiPrompt, setAiPrompt] = useState('');
    const [aiBusy, setAiBusy] = useState(false);
    const [aiResult, setAiResult] = useState<AiPreviewResponse | null>(null);

    const [n8nJson, setN8nJson] = useState('');
    const [n8nName, setN8nName] = useState('');
    const [n8nBusy, setN8nBusy] = useState(false);
    const [n8nResult, setN8nResult] = useState<N8nImportResponse | null>(null);

    function submitCreate(e: FormEvent) {
        e.preventDefault();
        createForm.post('/workflows', { onSuccess: () => createForm.reset() });
    }

    function submitImport(e: FormEvent) {
        e.preventDefault();
        importForm.post('/workflows/import', { onSuccess: () => importForm.reset() });
    }

    async function runAiBuilder(saveDraft: boolean) {
        if (!aiPrompt.trim()) return;
        setAiBusy(true);
        const res = await postJson<AiPreviewResponse>('/workflows/ai-draft', {
            prompt: aiPrompt,
            save_draft: saveDraft,
        });
        setAiBusy(false);
        setAiResult(res.data);
        if (saveDraft && res.ok && res.data.workflow_id) {
            router.reload({ only: ['workflows'] });
        }
    }

    async function submitN8nImport(e: FormEvent) {
        e.preventDefault();
        if (!n8nJson.trim()) return;
        setN8nBusy(true);
        const res = await postJson<N8nImportResponse>('/workflows/import/n8n', {
            n8n_json: n8nJson,
            name_override: n8nName.trim() || null,
        });
        setN8nBusy(false);
        setN8nResult(res.data);
        if (res.ok && res.data.workflow_id) {
            router.reload({ only: ['workflows'] });
        }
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

                    <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                        <h2 className="text-sm font-medium">AI Workflow Builder (Draft Only)</h2>
                        <p className="mt-1 text-xs text-zinc-400">
                            Generates a validated declarative DAG preview from natural language. Never auto-publishes.
                        </p>
                        <div className="mt-3 space-y-3">
                            <textarea
                                rows={3}
                                placeholder="When an order arrives, check inventory via HTTP, require human approval, and notify Slack"
                                value={aiPrompt}
                                onChange={(e) => setAiPrompt(e.target.value)}
                                className="w-full rounded-md border border-zinc-300 bg-transparent p-2 text-xs dark:border-zinc-700"
                            />
                            <div className="flex flex-wrap gap-2">
                                <button
                                    type="button"
                                    disabled={aiBusy || !aiPrompt.trim()}
                                    onClick={() => runAiBuilder(false)}
                                    className="rounded-md border border-zinc-600 px-3 py-1.5 text-xs hover:border-emerald-500 disabled:opacity-50"
                                >
                                    Preview DAG
                                </button>
                                <button
                                    type="button"
                                    disabled={aiBusy || !aiPrompt.trim()}
                                    onClick={() => runAiBuilder(true)}
                                    className="rounded-md bg-emerald-500 px-3 py-1.5 text-xs font-medium text-zinc-950 disabled:opacity-50"
                                >
                                    Generate & Save Draft
                                </button>
                            </div>
                            {aiResult?.preview && (
                                <div className="rounded-md border border-zinc-800 bg-zinc-950 p-3 text-xs">
                                    <div className="flex items-center justify-between">
                                        <span className="font-medium text-emerald-400">{aiResult.preview.name}</span>
                                        <span className="font-mono text-[11px] text-zinc-400">
                                            {aiResult.preview.definition.nodes.length} nodes ·{' '}
                                            {aiResult.preview.valid ? 'VALID DAG' : 'INVALID'}
                                        </span>
                                    </div>
                                    <p className="mt-1 text-[11px] text-zinc-400">
                                        Nodes: {aiResult.preview.definition.nodes.map((n) => n.type).join(' → ')}
                                    </p>
                                    {aiResult.workflow_id && (
                                        <Link
                                            href={`/workflows/${aiResult.workflow_id}`}
                                            className="mt-2 inline-block text-emerald-400 hover:underline"
                                        >
                                            Open Draft #{aiResult.workflow_id} in Studio →
                                        </Link>
                                    )}
                                </div>
                            )}
                        </div>
                    </section>

                    <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <h2 className="text-sm font-medium">n8n Workflow Importer (MIT Conversion Report)</h2>
                            <label className="cursor-pointer rounded border border-zinc-700 px-2.5 py-1 text-[11px] text-zinc-300 hover:border-emerald-500">
                                Upload .json file
                                <input
                                    type="file"
                                    accept=".json,application/json"
                                    className="hidden"
                                    onChange={(e) => {
                                        const file = e.target.files?.[0];
                                        if (!file) return;
                                        void file.text().then((content) => {
                                            setN8nJson(content);
                                            if (!n8nName.trim()) {
                                                setN8nName(file.name.replace(/\.json$/i, ''));
                                            }
                                        });
                                    }}
                                />
                            </label>
                        </div>
                        <form onSubmit={submitN8nImport} className="mt-3 space-y-3">
                            <input
                                type="text"
                                placeholder="Optional name override"
                                value={n8nName}
                                onChange={(e) => setN8nName(e.target.value)}
                                className="w-full rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-xs dark:border-zinc-700"
                            />
                            <textarea
                                rows={3}
                                required
                                placeholder="Paste JSON from n8n.io/workflows/ or upload a .json file above..."
                                value={n8nJson}
                                onChange={(e) => setN8nJson(e.target.value)}
                                className="w-full rounded-md border border-zinc-300 bg-zinc-950 p-2 font-mono text-xs text-emerald-300 dark:border-zinc-700"
                            />
                            <button
                                type="submit"
                                disabled={n8nBusy || !n8nJson.trim()}
                                className="rounded-md border border-emerald-500 px-4 py-1.5 text-xs font-medium text-emerald-400 disabled:opacity-50"
                            >
                                {n8nBusy ? 'Converting & Validating…' : 'Convert & Import n8n Draft'}
                            </button>
                            {n8nResult && (
                                <div className="space-y-2 rounded-md border border-zinc-800 bg-zinc-950 p-3 text-xs">
                                    {n8nResult.error && (
                                        <p className="text-red-400">{n8nResult.message ?? n8nResult.error}</p>
                                    )}
                                    {n8nResult.report && (
                                        <div className="space-y-1.5">
                                            <p className="font-medium text-emerald-400">
                                                Converted: {n8nResult.report.converted_nodes.length} · Unsupported:{' '}
                                                {n8nResult.report.unsupported_nodes.length} · Credentials:{' '}
                                                {n8nResult.report.credentials_to_configure.length} · JS Expressions:{' '}
                                                {n8nResult.report.unconverted_expressions.length}
                                            </p>
                                            {n8nResult.report.unsupported_nodes.length > 0 && (
                                                <p className="text-[11px] text-zinc-400">
                                                    Unsupported:{' '}
                                                    {n8nResult.report.unsupported_nodes.slice(0, 6).join(', ')}
                                                    {n8nResult.report.unsupported_nodes.length > 6 ? '…' : ''}
                                                </p>
                                            )}
                                            {n8nResult.report.semantic_differences.map((diff) => (
                                                <p key={diff} className="text-[11px] text-amber-300">
                                                    ⚠ {diff}
                                                </p>
                                            ))}
                                            {n8nResult.workflow_id && (
                                                <Link
                                                    href={`/workflows/${n8nResult.workflow_id}`}
                                                    className="mt-1 inline-block font-medium text-emerald-400 hover:underline"
                                                >
                                                    Open Imported Draft #{n8nResult.workflow_id} in Studio →
                                                </Link>
                                            )}
                                        </div>
                                    )}
                                </div>
                            )}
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
