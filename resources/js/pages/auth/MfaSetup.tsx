import { Head, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';

interface MfaSetupProps {
    secret: string;
    provisioningUri: string;
}

export default function MfaSetup({ secret, provisioningUri }: MfaSetupProps) {
    const form = useForm({ code: '' });
    const [copied, setCopied] = useState(false);

    function submit(e: FormEvent) {
        e.preventDefault();
        form.post('/mfa/setup');
    }

    async function copySecret() {
        await navigator.clipboard.writeText(secret);
        setCopied(true);
    }

    return (
        <>
            <Head title="Enroll Multi-Factor Authentication" />
            <main className="mx-auto flex min-h-screen max-w-lg flex-col justify-center px-6 py-12">
                <h1 className="text-2xl font-semibold">Set up TOTP MFA</h1>
                <p className="mt-1 text-sm text-zinc-400">
                    Add this secret to your authenticator app, then enter the 6-digit code to finish enrollment.
                </p>

                <div className="mt-6 rounded-lg border border-zinc-800 bg-zinc-900 p-4">
                    <p className="text-xs font-medium text-zinc-400">Base32 Secret</p>
                    <div className="mt-2 flex items-center justify-between gap-3">
                        <code className="break-all font-mono text-sm text-emerald-400">{secret}</code>
                        <button
                            type="button"
                            onClick={() => void copySecret()}
                            className="shrink-0 rounded-md border border-zinc-700 px-2.5 py-1 text-xs hover:border-emerald-500"
                        >
                            {copied ? 'Copied' : 'Copy'}
                        </button>
                    </div>
                    <p className="mt-3 break-all font-mono text-[11px] text-zinc-500">{provisioningUri}</p>
                </div>

                <form onSubmit={submit} className="mt-6 space-y-4">
                    <div>
                        <label htmlFor="code" className="block text-sm font-medium">
                            6-digit authentication code
                        </label>
                        <input
                            id="code"
                            type="text"
                            inputMode="numeric"
                            required
                            value={form.data.code}
                            onChange={(e) => form.setData('code', e.target.value)}
                            className="mt-1 w-full rounded-md border border-zinc-700 bg-zinc-900 px-3 py-2 font-mono text-sm"
                        />
                        {form.errors.code && <p className="mt-1 text-xs text-red-400">{form.errors.code}</p>}
                    </div>
                    <button
                        type="submit"
                        disabled={form.processing}
                        className="w-full rounded-md bg-emerald-500 px-4 py-2 text-sm font-medium text-zinc-950 hover:bg-emerald-400 disabled:opacity-50"
                    >
                        Verify & Enable MFA
                    </button>
                </form>
            </main>
        </>
    );
}
