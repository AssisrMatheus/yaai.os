package os.yaai.tv

import android.app.AlertDialog
import android.content.DialogInterface
import android.widget.ArrayAdapter

// screen: docs/screens/tv-home.screen.md#typography
internal fun AlertDialog.Builder.choices(
    labels: Array<out CharSequence>, select: DialogInterface.OnClickListener
): AlertDialog.Builder = setAdapter(ArrayAdapter(context, R.layout.choice, labels), select)

internal fun AlertDialog.Builder.checkedChoices(
    labels: Array<out CharSequence>, selected: Int, select: DialogInterface.OnClickListener
): AlertDialog.Builder = setSingleChoiceItems(
    ArrayAdapter(context, R.layout.checked_choice, labels), selected, select
)
