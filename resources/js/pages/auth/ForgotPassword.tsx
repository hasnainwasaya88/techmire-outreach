import { Form, Link } from '@inertiajs/react';

import Field from '../../components/Field';
import GuestLayout from '../../layouts/GuestLayout';

export default function ForgotPassword() {
    return (
        <GuestLayout title="Reset your password">
            <Form action="/forgot-password" method="post" className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <Field label="Email" name="email" type="email" autoComplete="username" error={errors.email} />
                        <button
                            disabled={processing}
                            className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                        >
                            Email me a reset link
                        </button>
                        <Link href="/login" className="text-center text-sm text-indigo-600">
                            Back to log in
                        </Link>
                    </>
                )}
            </Form>
        </GuestLayout>
    );
}
