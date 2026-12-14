import { Head, Link, usePage } from '@inertiajs/react';
import { translate } from '@/i18n/messages';
import AppLayout from '@/layouts/AppLayout';
import type { SharedProps } from '@/types/shared';

interface DocsIndexProps {
    meta: {
        version: string;
        node_count: number;
        rls_tables: number;
    };
}

export default function DocsIndex({ meta }: DocsIndexProps) {
    const { props } = usePage<SharedProps>();
    const title = translate(props.locale, 'docs.title');

    return (
        <AppLayout title={title}>
            <Head title={title} />

            <div className="space-y-6 text-xs leading-relaxed">
                <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-sm font-semibold">Laravel Rust Automation v{meta.version} (100% MIT)</h2>
                    <p className="mt-2 text-zinc-400">
                        Open-source Rust-first workflow automation, durable execution, and AI agent orchestration
                        platform with {meta.node_count} registered nodes, {meta.rls_tables} PostgreSQL Row-Level
                        Security forced tenant tables, encrypted credential vault, DNS-pinned SSRF protection, and
                        zero-runtime-Node production deployment.
                    </p>
                </section>

                <div className="grid gap-6 lg:grid-cols-2">
                    <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                        <h3 className="text-sm font-semibold">CLI Quick Reference (`automation`)</h3>
                        <pre className="mt-3 overflow-x-auto rounded bg-zinc-950 p-3 font-mono text-[11px] text-emerald-300">
                            {`automation setup
automation doctor
automation migrate --force
automation serve
automation worker
automation scheduler
automation make:node my_node
automation make:trigger my_trigger
automation make:integration my_connector
automation make:workflow workflow.json
automation workflow:validate workflow.json
automation workflow:export 1 --output=wf.json
automation workflow:import wf.json --org=1 --user=1
automation workflow:execute 1 --org=1 --user=1
automation credentials:rotate 1 --org=1 --user=1
automation backup --output=backup.sql
automation version`}
                        </pre>
                    </section>

                    <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                        <h3 className="text-sm font-semibold">Versioned REST API (`/api/v1`)</h3>
                        <ul className="mt-3 space-y-1.5 font-mono text-[11px] text-zinc-300">
                            <li>GET /api/v1/nodes — Registered node catalog</li>
                            <li>GET /api/v1/workflows — List tenant workflows</li>
                            <li>POST /api/v1/workflows — Create workflow draft</li>
                            <li>POST /api/v1/workflows/&#123;id&#125;/publish — Publish immutable version</li>
                            <li>POST /api/v1/workflows/&#123;id&#125;/execute — Trigger durable execution</li>
                            <li>GET /api/v1/executions — List tenant executions</li>
                            <li>POST /api/v1/executions/&#123;id&#125;/cancel — Cancel execution</li>
                            <li>GET /api/v1/credentials — Vault metadata (no secrets)</li>
                            <li>GET /api/v1/audit — Immutable audit trail</li>
                            <li>POST /api/webhooks/&#123;token&#125; — HMAC-verified webhook trigger</li>
                        </ul>
                        <div className="mt-4 flex gap-3">
                            <Link href="/integrations" className="text-emerald-400 hover:underline">
                                Browse Node Catalog →
                            </Link>
                            <Link href="/workflows" className="text-emerald-400 hover:underline">
                                Open Workflows →
                            </Link>
                        </div>
                    </section>
                </div>

                <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                    <h3 className="text-sm font-semibold">
                        Embedding in Laravel Rust SaaS Kit (`laravel-rust-automation-sdk`)
                    </h3>
                    <pre className="mt-3 overflow-x-auto rounded bg-zinc-950 p-3 font-mono text-[11px] text-emerald-300">
                        {`use laravel_rust_automation_sdk::prelude::*;

let engine = EmbeddedEngineBuilder::new()
    .with_domain_action(Arc::new(CreateProjectAction))
    .with_audit_sink(Arc::new(SaasKitAuditSink))
    .build();

let result = engine
    .execute_in_process(&principal, "ERP Order Pipeline", &definition, input)
    .await?;`}
                    </pre>
                </section>
            </div>
        </AppLayout>
    );
}
