import { Form } from '@inertiajs/react';

import Field from '../../components/Field';
import GuestLayout from '../../layouts/GuestLayout';

export default function ResetPassword({ token, email }: { token: string; email: string }) {
    return (
        <GuestLayout title="Choose a new password">
            <Form action="/reset-password" method="post" className="flex flex-col gap-4">
                {({ errors, processing }) => (
                    <>
                        <input type="hidden" name="token" value={token} />
                        <Field
                            label="Email"
                            name="email"
                            type="email"
                            defaultValue={email}
                            autoComplete="username"
                            readOnly
                            error={errors.email}
                        />
                        <Field
                            label="New password"
                            name="password"
                            type="password"
                            autoComplete="new-password"
                            error={errors.password}
                        />
                        <Field
                            label="Confirm password"
                            name="password_confirmation"
                            type="password"
                            autoComplete="new-password"
                        />
                        <button
                            disabled={processing}
                            className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                        >
                            Reset password
                        </button>
                    </>
                )}
            </Form>
        </GuestLayout>
    );
}
