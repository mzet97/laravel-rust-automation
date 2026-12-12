import { Head } from '@inertiajs/react';

interface WelcomeProps {
    name: string;
    milestone: string;
}

export default function Welcome({ name, milestone }: WelcomeProps) {
    return (
        <>
            <Head title={name} />
            <main className="mx-auto flex min-h-screen max-w-4xl flex-col justify-center px-6 py-16">
                <div className="mb-4 inline-flex w-fit items-center gap-2 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-3 py-1 text-xs font-medium text-emerald-300">
                    <span>MIT Open Source</span>
                    <span>•</span>
                    <span>{milestone}</span>
                </div>
                <h1 className="text-4xl font-semibold tracking-tight text-zinc-50 sm:text-5xl">{name}</h1>
                <p className="mt-4 max-w-2xl text-base leading-relaxed text-zinc-400">
                    Workflow automation, system integration, durable execution, and AI agent orchestration built on
                    Laravel for Rust.
                </p>
                <div className="mt-8 grid gap-4 sm:grid-cols-3">
                    <div className="rounded-lg border border-zinc-800 bg-zinc-900/70 p-4">
                        <h2 className="text-sm font-medium text-zinc-200">Rust First</h2>
                        <p className="mt-1 text-xs text-zinc-400">
                            Native Rust backend with Laravel Rust 0.3.0 durable workflows and queues.
                        </p>
                    </div>
                    <div className="rounded-lg border border-zinc-800 bg-zinc-900/70 p-4">
                        <h2 className="text-sm font-medium text-zinc-200">Secure by Default</h2>
                        <p className="mt-1 text-xs text-zinc-400">
                            Multi-tenant isolation, mandatory MFA, typed RBAC, and SSRF protection.
                        </p>
                    </div>
                    <div className="rounded-lg border border-zinc-800 bg-zinc-900/70 p-4">
                        <h2 className="text-sm font-medium text-zinc-200">Spec-Driven</h2>
                        <p className="mt-1 text-xs text-zinc-400">
                            Verified capabilities only — backed by automated tests and ADRs.
                        </p>
                    </div>
                </div>
            </main>
        </>
    );
}
