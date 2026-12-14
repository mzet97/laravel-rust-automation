import { Head, router, usePage } from '@inertiajs/react';
import { type FormEvent, useMemo, useState } from 'react';
import type {
    CredentialSummary,
    ExecutionSummary,
    NodeDescriptor,
    NodeExecutionRow,
    WorkflowDefinition,
} from '@/automation/types';
import WorkflowStudio from '@/automation/WorkflowStudio';
import AppLayout from '@/layouts/AppLayout';
import { postJson } from '@/lib/csrf';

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

interface WebhookRecord {
    id: number;
    path_token: string;
    environment: string;
    require_signature: boolean;
    response_mode: string;
    is_active: boolean;
}

interface ScheduleRecord {
    id: number;
    cron_expression: string;
    timezone: string;
    overlap_policy: string;
    is_active: boolean;
    next_run_at: string;
}

interface DomainEventRecord {
    id: number;
    event_name: string;
    is_active: boolean;
}

interface WorkflowShowProps {
    workflow: WorkflowRecord;
    versions: VersionRecord[];
    executions: ExecutionSummary[];
    latestNodeExecutions: NodeExecutionRow[];
    credentials: CredentialSummary[];
    nodeCatalog: NodeDescriptor[];
    webhooks: WebhookRecord[];
    schedules: ScheduleRecord[];
    domainEvents: DomainEventRecord[];
    canUpdate: boolean;
    canPublish: boolean;
    canExecute: boolean;
}

export default function WorkflowShow({
    workflow,
    versions,
    executions,
    latestNodeExecutions,
    credentials,
    nodeCatalog,
    webhooks,
    schedules,
    domainEvents,
    canUpdate,
    canPublish,
    canExecute,
}: WorkflowShowProps) {
    const page = usePage<{ errors?: { draft_definition_json?: string } }>();
    const parsedDefinition = useMemo<WorkflowDefinition>(() => {
        try {
            return JSON.parse(workflow.draft_definition_json) as WorkflowDefinition;
        } catch {
            return { schema_version: 1, nodes: [], edges: [] };
        }
    }, [workflow.draft_definition_json]);

    const [createdWebhook, setCreatedWebhook] = useState<{
        webhook_path: string;
        signing_secret: string;
    } | null>(null);
    const [cronExpr, setCronExpr] = useState('*/15 * * * *');
    const [timezone, setTimezone] = useState('UTC');
    const [eventName, setEventName] = useState('');
    const [triggerMsg, setTriggerMsg] = useState<string | null>(null);
    const [triggerErr, setTriggerErr] = useState<string | null>(null);

    async function createWebhook() {
        setTriggerErr(null);
        setTriggerMsg(null);
        const res = await postJson<{ webhook_path?: string; signing_secret?: string; message?: string }>(
            `/workflows/${workflow.id}/webhooks`,
            { environment: 'production', require_signature: true, response_mode: 'async' },
        );
        if (res.ok && res.data.webhook_path && res.data.signing_secret) {
            setCreatedWebhook({
                webhook_path: res.data.webhook_path,
                signing_secret: res.data.signing_secret,
            });
            setTriggerMsg('HMAC webhook endpoint created. Copy the signing secret now — it is shown once.');
            router.reload({ only: ['webhooks'] });
        } else {
            setTriggerErr(res.data.message ?? `Failed to create webhook (HTTP ${res.status}).`);
        }
    }

    async function createSchedule(e: FormEvent) {
        e.preventDefault();
        setTriggerErr(null);
        setTriggerMsg(null);
        const res = await postJson<{ id?: number; message?: string }>(`/workflows/${workflow.id}/schedules`, {
            cron_expression: cronExpr,
            timezone,
            overlap_policy: 'skip',
        });
        if (res.ok) {
            setTriggerMsg('Cron schedule registered.');
            router.reload({ only: ['schedules'] });
        } else {
            setTriggerErr(res.data.message ?? `Invalid cron schedule (HTTP ${res.status}).`);
        }
    }

    async function createDomainEvent(e: FormEvent) {
        e.preventDefault();
        if (!eventName.trim()) return;
        setTriggerErr(null);
        setTriggerMsg(null);
        const res = await postJson<{ id?: number; message?: string }>(`/workflows/${workflow.id}/events`, {
            event_name: eventName.trim(),
        });
        if (res.ok) {
            setEventName('');
            setTriggerMsg('Domain event subscription created.');
            router.reload({ only: ['domainEvents'] });
        } else {
            setTriggerErr(res.data.message ?? `Failed to subscribe domain event (HTTP ${res.status}).`);
        }
    }

    return (
        <AppLayout title={`Studio · ${workflow.name}`}>
            <Head title={`Studio · ${workflow.name}`} />
            <WorkflowStudio
                workflowId={workflow.id}
                initialName={workflow.name}
                initialDescription={workflow.description ?? ''}
                initialStatus={workflow.status}
                initialDefinition={parsedDefinition}
                publishedVersionId={workflow.published_version_id}
                versions={versions}
                executions={executions}
                latestNodeExecutions={latestNodeExecutions}
                credentials={credentials}
                nodeCatalog={nodeCatalog}
                canUpdate={canUpdate}
                canPublish={canPublish}
                canExecute={canExecute}
                serverValidationError={page.props.errors?.draft_definition_json}
            />

            <section className="mt-6 rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                <h2 className="text-sm font-semibold">Automated Triggers (Webhooks, Schedules & Domain Events)</h2>

                {triggerMsg && (
                    <p className="mt-2 rounded border border-emerald-500/40 bg-emerald-500/10 px-3 py-1.5 text-xs text-emerald-300">
                        {triggerMsg}
                    </p>
                )}
                {triggerErr && (
                    <p className="mt-2 rounded border border-red-500/40 bg-red-500/10 px-3 py-1.5 text-xs text-red-300">
                        {triggerErr}
                    </p>
                )}
                {createdWebhook && (
                    <div className="mt-3 rounded border border-amber-500/40 bg-amber-500/10 p-3 font-mono text-xs text-amber-200">
                        <div>Endpoint: POST {createdWebhook.webhook_path}</div>
                        <div className="mt-1 break-all">One-time HMAC Secret: {createdWebhook.signing_secret}</div>
                    </div>
                )}

                <div className="mt-4 grid gap-5 lg:grid-cols-3">
                    <div className="space-y-3 rounded-md border border-zinc-800 p-4 text-xs">
                        <div className="flex items-center justify-between">
                            <h3 className="font-semibold">HMAC Webhooks ({webhooks.length})</h3>
                            {canUpdate && (
                                <button
                                    type="button"
                                    onClick={createWebhook}
                                    className="rounded bg-emerald-500 px-2.5 py-1 text-[11px] font-medium text-zinc-950"
                                >
                                    + New Webhook
                                </button>
                            )}
                        </div>
                        {webhooks.length === 0 ? (
                            <p className="text-zinc-500">No webhook endpoints bound yet.</p>
                        ) : (
                            <ul className="space-y-1.5 font-mono text-[11px]">
                                {webhooks.map((wh) => (
                                    <li key={wh.id} className="truncate text-zinc-300">
                                        POST /api/webhooks/{wh.path_token} ({wh.environment})
                                    </li>
                                ))}
                            </ul>
                        )}
                    </div>

                    <div className="space-y-3 rounded-md border border-zinc-800 p-4 text-xs">
                        <h3 className="font-semibold">Cron Schedules ({schedules.length})</h3>
                        {canUpdate && (
                            <form onSubmit={createSchedule} className="flex flex-wrap gap-2">
                                <input
                                    type="text"
                                    value={cronExpr}
                                    onChange={(e) => setCronExpr(e.target.value)}
                                    placeholder="*/15 * * * *"
                                    className="w-32 rounded border border-zinc-700 bg-transparent px-2 py-1 font-mono text-[11px]"
                                />
                                <input
                                    type="text"
                                    value={timezone}
                                    onChange={(e) => setTimezone(e.target.value)}
                                    placeholder="UTC"
                                    className="w-24 rounded border border-zinc-700 bg-transparent px-2 py-1 text-[11px]"
                                />
                                <button
                                    type="submit"
                                    className="rounded border border-emerald-500 px-2.5 py-1 text-[11px] text-emerald-400"
                                >
                                    Add
                                </button>
                            </form>
                        )}
                        {schedules.length === 0 ? (
                            <p className="text-zinc-500">No schedules configured.</p>
                        ) : (
                            <ul className="space-y-1.5 font-mono text-[11px] text-zinc-300">
                                {schedules.map((sc) => (
                                    <li key={sc.id}>
                                        {sc.cron_expression} ({sc.timezone}) · overlap: {sc.overlap_policy}
                                    </li>
                                ))}
                            </ul>
                        )}
                    </div>

                    <div className="space-y-3 rounded-md border border-zinc-800 p-4 text-xs">
                        <h3 className="font-semibold">Domain Events ({domainEvents.length})</h3>
                        {canUpdate && (
                            <form onSubmit={createDomainEvent} className="flex gap-2">
                                <input
                                    type="text"
                                    value={eventName}
                                    onChange={(e) => setEventName(e.target.value)}
                                    placeholder="OrderCreated"
                                    className="flex-1 rounded border border-zinc-700 bg-transparent px-2 py-1 font-mono text-[11px]"
                                />
                                <button
                                    type="submit"
                                    className="rounded border border-emerald-500 px-2.5 py-1 text-[11px] text-emerald-400"
                                >
                                    Subscribe
                                </button>
                            </form>
                        )}
                        {domainEvents.length === 0 ? (
                            <p className="text-zinc-500">No domain event triggers bound.</p>
                        ) : (
                            <ul className="space-y-1.5 font-mono text-[11px] text-zinc-300">
                                {domainEvents.map((ev) => (
                                    <li key={ev.id}>{ev.event_name}</li>
                                ))}
                            </ul>
                        )}
                    </div>
                </div>
            </section>
        </AppLayout>
    );
}
