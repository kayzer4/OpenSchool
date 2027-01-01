package dev.daybrite.openschool;

import android.view.View;
import androidx.core.content.ContextCompat;
import com.google.android.material.textfield.TextInputLayout;

/** Adds credential icons inside Day's native Material text field. */
public final class AuthInput {
    private AuthInput() {}

    public static void configure(View view, boolean password) {
        if (!(view instanceof TextInputLayout)) return;
        TextInputLayout box = (TextInputLayout) view;
        int icon = box.getResources().getIdentifier(
                password ? "auth_lock" : "auth_user", "drawable", box.getContext().getPackageName());
        if (icon != 0) {
            box.setStartIconDrawable(ContextCompat.getDrawable(box.getContext(), icon));
            box.setStartIconContentDescription(null);
        }
        if (password) {
            box.setEndIconMode(TextInputLayout.END_ICON_PASSWORD_TOGGLE);
        }
    }
}
