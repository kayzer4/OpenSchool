package dev.daybrite.openschool;

import android.view.View;
import android.view.ViewGroup;
import com.google.android.material.appbar.MaterialToolbar;

/** Keeps the login navigation title at the leading edge of its native app bar. */
public final class AuthChrome {
    private AuthChrome() {}

    public static void alignTitle(View root) {
        if (root instanceof MaterialToolbar) {
            ((MaterialToolbar) root).setTitleCentered(false);
            return;
        }
        if (root instanceof ViewGroup) {
            ViewGroup group = (ViewGroup) root;
            for (int i = 0; i < group.getChildCount(); i++) {
                alignTitle(group.getChildAt(i));
            }
        }
    }
}
