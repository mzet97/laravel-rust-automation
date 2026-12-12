import { Head, Link } from '@inertiajs/react';
import { useState } from 'react';

interface MfaRecoveryCodesProps {
    recoveryCodes: string[];
}

export default function MfaRecoveryCodes({ recoveryCodes }: MfaRecoveryCodesProps) {
    const [copied, setCopied] = useState(false);

    async function copyAll() {
        await navigator.clipboard.writeText(recoveryCodes.join('\n'));
        setCopied(true);
    }

    return (
        <>
            <Head title="MFA Recovery Codes" />
            <main className="mx-auto flex min-h-screen max-w-lg flex-col justify-center px-6 py-12">
                <h1 className="text-2xl font-semibold">Save your recovery codes</h1>
                <p className="mt-1 text-sm text-zinc-400">
                    Each code can be used once if you lose access to your authenticator. They will not be shown again.
                </p>

                <div className="mt-6 grid grid-cols-2 gap-2 rounded-lg border border-zinc-800 bg-zinc-900 p-4 font-mono text-sm text-emerald-300">
                    {recoveryCodes.map((code) => (
                        <div key={code}>{code}</div>
                    ))}
                </div>

                <div className="mt-6 flex items-center gap-3">
                    <button
                        type="button"
                        onClick={() => void copyAll()}
                        className="rounded-md border border-zinc-700 px-4 py-2 text-sm hover:border-emerald-500"
                    >
                        {copied ? 'Copied' : 'Copy all codes'}
                    </button>
                    <Link
                        href="/dashboard"
                        className="rounded-md bg-emerald-500 px-4 py-2 text-sm font-medium text-zinc-950 hover:bg-emerald-400"
                    >
                        Continue to Dashboard
                    </Link>
                </div>
            </main>
        </>
    );
}
