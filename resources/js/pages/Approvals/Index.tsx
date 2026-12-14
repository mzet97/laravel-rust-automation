import { Head, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';
import { translate } from '@/i18n/messages';
import AppLayout from '@/layouts/AppLayout';
import { postJson } from '@/lib/csrf';
import type { SharedProps } from '@/types/shared';

interface ApprovalRow {
    id: number;
    execution_id: number;
    node_id: string;
    prompt: string;
    status: string;
    decided_by_user_id: number | null;
    decision_note: string | null;
    decided_at: string | null;
    created_at: string;
}

interface ApprovalsIndexProps {
    approvals: ApprovalRow[];
    canDecide: boolean;
}

export default function ApprovalsIndex({ approvals, canDecide }: ApprovalsIndexProps) {
    const { props } = usePage<SharedProps>();
    const title = translate(props.locale, 'approvals.title');
    const [notes, setNotes] = useState<Record<number, string>>({});
    const [busyId, setBusyId] = useState<number | null>(null);
    const [feedback, setFeedback] = useState<string | null>(null);
    const [error, setError] = useState<string | null>(null);

    async function submitDecision(approvalId: number, approved: boolean) {
        setBusyId(approvalId);
        setFeedback(null);
        setError(null);
        const res = await postJson<{ status?: string; message?: string }>(`/approvals/${approvalId}/decisions`, {
            approved,
            note: notes[approvalId] ?? null,
        });
        setBusyId(null);
        if (res.ok) {
            setFeedback(
                `Approval #${approvalId} marked as ${res.data.status ?? (approved ? 'approved' : 'rejected')}.`,
            );
            router.reload({ only: ['approvals'] });
        } else {
            setError(res.data.message ?? `Failed to submit decision (HTTP ${res.status}).`);
        }
    }

    const pendingCount = approvals.filter((a) => a.status === 'pending').length;

    return (
        <AppLayout title={title}>
            <Head title={title} />

            <div className="mb-4 flex items-center justify-between text-xs text-zinc-400">
                <span>
                    {pendingCount} pending · {approvals.length} total approval request(s)
                </span>
                <Link href="/executions" className="text-emerald-400 hover:underline">
                    View all executions
                </Link>
            </div>

            {feedback && (
                <div className="mb-4 rounded-md border border-emerald-500/40 bg-emerald-500/10 px-4 py-2 text-xs text-emerald-300">
                    {feedback}
                </div>
            )}
            {error && (
                <div className="mb-4 rounded-md border border-red-500/40 bg-red-500/10 px-4 py-2 text-xs text-red-300">
                    {error}
                </div>
            )}

            <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                {approvals.length === 0 ? (
                    <p className="text-sm text-zinc-500">
                        No human-in-the-loop approval gates have been triggered for this organization yet. Add a{' '}
                        <code className="font-mono text-emerald-400">flow.human_approval</code> node to a workflow to
                        pause execution for operator review.
                    </p>
                ) : (
                    <div className="divide-y divide-zinc-200 dark:divide-zinc-800">
                        {approvals.map((item) => {
                            const isPending = item.status === 'pending';
                            return (
                                <div key={item.id} className="space-y-2 py-4">
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                        <div className="flex items-center gap-2">
                                            <span className="font-mono text-xs text-zinc-400">#{item.id}</span>
                                            <Link
                                                href={`/executions/${item.execution_id}`}
                                                className="text-xs font-medium text-emerald-400 hover:underline"
                                            >
                                                Execution #{item.execution_id}
                                            </Link>
                                            <span className="rounded bg-zinc-800 px-2 py-0.5 font-mono text-[11px] text-zinc-300">
                                                node: {item.node_id}
                                            </span>
                                        </div>
                                        <span
                                            className={`rounded-full px-2.5 py-0.5 font-mono text-[11px] ${
                                                item.status === 'approved'
                                                    ? 'bg-emerald-500/15 text-emerald-300'
                                                    : item.status === 'rejected'
                                                      ? 'bg-red-500/15 text-red-300'
                                                      : 'bg-amber-500/15 text-amber-300'
                                            }`}
                                        >
                                            {item.status}
                                        </span>
                                    </div>

                                    <p className="text-sm text-zinc-200">{item.prompt}</p>

                                    {item.decision_note && (
                                        <p className="text-xs text-zinc-400">Decision note: {item.decision_note}</p>
                                    )}

                                    {isPending && canDecide && (
                                        <div className="mt-2 flex flex-wrap items-center gap-2">
                                            <input
                                                type="text"
                                                placeholder="Optional audit note"
                                                value={notes[item.id] ?? ''}
                                                onChange={(e) =>
                                                    setNotes((prev) => ({ ...prev, [item.id]: e.target.value }))
                                                }
                                                className="min-w-64 flex-1 rounded-md border border-zinc-300 bg-transparent px-3 py-1 text-xs dark:border-zinc-700"
                                            />
                                            <button
                                                type="button"
                                                disabled={busyId === item.id}
                                                onClick={() => submitDecision(item.id, true)}
                                                className="rounded-md bg-emerald-500 px-3 py-1 text-xs font-medium text-zinc-950 hover:bg-emerald-400 disabled:opacity-50"
                                            >
                                                Approve
                                            </button>
                                            <button
                                                type="button"
                                                disabled={busyId === item.id}
                                                onClick={() => submitDecision(item.id, false)}
                                                className="rounded-md border border-red-500/50 px-3 py-1 text-xs font-medium text-red-400 hover:bg-red-500/10 disabled:opacity-50"
                                            >
                                                Reject
                                            </button>
                                        </div>
                                    )}
                                </div>
                            );
                        })}
                    </div>
                )}
            </section>
        </AppLayout>
    );
}
