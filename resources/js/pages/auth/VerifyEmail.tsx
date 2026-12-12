import { Head, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

interface VerifyEmailProps {
    email: string;
}

export default function VerifyEmail({ email }: VerifyEmailProps) {
    const form = useForm({});

    function resend(e: FormEvent) {
        e.preventDefault();
        form.post('/verify-email');
    }

    return (
        <>
            <Head title="Verify email" />
            <main className="mx-auto flex min-h-screen max-w-md flex-col justify-center px-6 py-12">
                <h1 className="text-2xl font-semibold">Verify your email</h1>
                <p className="mt-2 text-sm text-zinc-400">
                    We sent a signed verification link to <strong className="text-zinc-200">{email}</strong>.
                </p>
                <form onSubmit={resend} className="mt-6">
                    <button
                        type="submit"
                        disabled={form.processing}
                        className="rounded-md bg-emerald-500 px-4 py-2 text-sm font-medium text-zinc-950 hover:bg-emerald-400 disabled:opacity-50"
                    >
                        Resend verification email
                    </button>
                </form>
            </main>
        </>
    );
}
